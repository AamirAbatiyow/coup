use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct CapConfig {
    pub max_http_per_ip: u32,
    pub max_ws_per_ip: u32,
    pub max_http_global: u32,
    pub max_ws_global: u32,
}

impl Default for CapConfig {
    fn default() -> Self {
        Self {
            max_http_per_ip: 32,
            max_ws_per_ip: 8,
            max_http_global: 4096,
            max_ws_global: 2048,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Counts {
    http: u32,
    ws: u32,
}

#[derive(Debug, Default)]
struct Inner {
    per_ip: HashMap<IpAddr, Counts>,
    http_global: u32,
    ws_global: u32,
}

#[derive(Clone, Debug)]
pub struct IpCaps {
    inner: Arc<Mutex<Inner>>,
    config: CapConfig,
}

#[derive(Debug)]
pub struct HttpGuard {
    caps: IpCaps,
    ip: IpAddr,
}

#[derive(Debug)]
pub struct WsGuard {
    caps: IpCaps,
    ip: IpAddr,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapReject {
    HttpPerIp,
    WsPerIp,
    HttpGlobal,
    WsGlobal,
}

impl IpCaps {
    pub fn new(config: CapConfig) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner::default())),
            config,
        }
    }

    pub fn try_http(&self, ip: IpAddr) -> Result<HttpGuard, CapReject> {
        let mut inner = self.inner.lock().expect("ip cap mutex");
        if inner.http_global >= self.config.max_http_global {
            return Err(CapReject::HttpGlobal);
        }
        let counts = inner.per_ip.entry(ip).or_default();
        if counts.http >= self.config.max_http_per_ip {
            return Err(CapReject::HttpPerIp);
        }
        counts.http += 1;
        inner.http_global += 1;
        Ok(HttpGuard {
            caps: self.clone(),
            ip,
        })
    }

    pub fn try_ws(&self, ip: IpAddr) -> Result<WsGuard, CapReject> {
        let mut inner = self.inner.lock().expect("ip cap mutex");
        if inner.ws_global >= self.config.max_ws_global {
            return Err(CapReject::WsGlobal);
        }
        let counts = inner.per_ip.entry(ip).or_default();
        if counts.ws >= self.config.max_ws_per_ip {
            return Err(CapReject::WsPerIp);
        }
        counts.ws += 1;
        inner.ws_global += 1;
        Ok(WsGuard {
            caps: self.clone(),
            ip,
        })
    }

    fn release_http(&self, ip: IpAddr) {
        let mut inner = self.inner.lock().expect("ip cap mutex");
        inner.http_global = inner.http_global.saturating_sub(1);
        if let Some(counts) = inner.per_ip.get_mut(&ip) {
            counts.http = counts.http.saturating_sub(1);
            if counts.http == 0 && counts.ws == 0 {
                inner.per_ip.remove(&ip);
            }
        }
    }

    fn release_ws(&self, ip: IpAddr) {
        let mut inner = self.inner.lock().expect("ip cap mutex");
        inner.ws_global = inner.ws_global.saturating_sub(1);
        if let Some(counts) = inner.per_ip.get_mut(&ip) {
            counts.ws = counts.ws.saturating_sub(1);
            if counts.http == 0 && counts.ws == 0 {
                inner.per_ip.remove(&ip);
            }
        }
    }
}

impl Drop for HttpGuard {
    fn drop(&mut self) {
        self.caps.release_http(self.ip);
    }
}

impl Drop for WsGuard {
    fn drop(&mut self) {
        self.caps.release_ws(self.ip);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn per_ip_http_cap_releases_on_drop() {
        let caps = IpCaps::new(CapConfig {
            max_http_per_ip: 1,
            max_ws_per_ip: 1,
            max_http_global: 8,
            max_ws_global: 8,
        });
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let guard = caps.try_http(ip).unwrap();
        assert_eq!(caps.try_http(ip).unwrap_err(), CapReject::HttpPerIp);
        drop(guard);
        assert!(caps.try_http(ip).is_ok());
    }

    #[test]
    fn ws_cap_is_independent_of_http_cap() {
        let caps = IpCaps::new(CapConfig {
            max_http_per_ip: 1,
            max_ws_per_ip: 1,
            max_http_global: 8,
            max_ws_global: 8,
        });
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let _http = caps.try_http(ip).unwrap();
        let _ws = caps.try_ws(ip).unwrap();
        assert_eq!(caps.try_ws(ip).unwrap_err(), CapReject::WsPerIp);
    }
}
