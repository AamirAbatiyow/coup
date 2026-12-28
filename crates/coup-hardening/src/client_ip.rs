use std::net::{IpAddr, SocketAddr};

use ipnet::IpNet;

/// Resolve the client IP at the trust boundary.
///
/// Forwarded headers are ignored unless the TCP peer is a trusted proxy.
/// That stops a direct client from rotating `X-Forwarded-For` to dodge caps.
pub fn client_ip(
    peer: SocketAddr,
    forwarded_for: Option<&str>,
    real_ip: Option<&str>,
    trusted_proxies: &[IpNet],
) -> IpAddr {
    let peer_ip = canonicalize(peer.ip());
    if !is_trusted(peer_ip, trusted_proxies) {
        return peer_ip;
    }

    if let Some(xff) = forwarded_for {
        if let Some(ip) = first_forwarded_ip(xff) {
            return ip;
        }
    }
    if let Some(real) = real_ip {
        if let Ok(ip) = real.trim().parse::<IpAddr>() {
            return canonicalize(ip);
        }
    }
    peer_ip
}

pub fn parse_trusted_proxies(raw: &str) -> Result<Vec<IpNet>, String> {
    let mut nets = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Ok(net) = part.parse::<IpNet>() {
            nets.push(net);
            continue;
        }
        if let Ok(ip) = part.parse::<IpAddr>() {
            nets.push(IpNet::from(ip));
            continue;
        }
        return Err(format!("invalid trusted proxy `{part}`"));
    }
    Ok(nets)
}

fn is_trusted(ip: IpAddr, trusted_proxies: &[IpNet]) -> bool {
    trusted_proxies.iter().any(|net| net.contains(&ip))
}

fn first_forwarded_ip(xff: &str) -> Option<IpAddr> {
    xff.split(',')
        .map(str::trim)
        .find(|part| !part.is_empty())
        .and_then(|part| part.parse::<IpAddr>().ok())
        .map(canonicalize)
}

fn canonicalize(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map(IpAddr::V4)
            .unwrap_or(IpAddr::V6(v6)),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, SocketAddrV4};

    fn peer(ip: [u8; 4]) -> SocketAddr {
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::from(ip), 443))
    }

    #[test]
    fn ignores_forwarded_headers_from_untrusted_peer() {
        let ip = client_ip(
            peer([203, 0, 113, 10]),
            Some("198.51.100.9"),
            Some("198.51.100.9"),
            &["127.0.0.1/32".parse().unwrap()],
        );
        assert_eq!(ip, IpAddr::V4(Ipv4Addr::new(203, 0, 113, 10)));
    }

    #[test]
    fn trusts_forwarded_for_from_loopback_proxy() {
        let ip = client_ip(
            peer([127, 0, 0, 1]),
            Some("198.51.100.9, 127.0.0.1"),
            None,
            &["127.0.0.1/32".parse().unwrap()],
        );
        assert_eq!(ip, IpAddr::V4(Ipv4Addr::new(198, 51, 100, 9)));
    }
}
