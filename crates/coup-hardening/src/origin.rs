use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// A parsed browser Origin (`scheme://host[:port]`), never a raw header string.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Origin {
    scheme: Scheme,
    host: Host,
    port: u16,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Scheme {
    Http,
    Https,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum Host {
    Name(String),
    Ip(IpAddr),
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum OriginError {
    #[error("origin is empty")]
    Empty,
    #[error("origin is null")]
    Null,
    #[error("origin must be scheme://host[:port]")]
    Malformed,
    #[error("origin scheme must be http or https")]
    UnsupportedScheme,
}

impl Origin {
    pub fn parse(raw: &str) -> Result<Self, OriginError> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err(OriginError::Empty);
        }
        if raw.eq_ignore_ascii_case("null") {
            return Err(OriginError::Null);
        }
        if raw.contains('/') && !raw.contains("://") {
            return Err(OriginError::Malformed);
        }

        let (scheme_raw, rest) = raw.split_once("://").ok_or(OriginError::Malformed)?;
        let scheme = match scheme_raw.to_ascii_lowercase().as_str() {
            "http" => Scheme::Http,
            "https" => Scheme::Https,
            _ => return Err(OriginError::UnsupportedScheme),
        };

        if rest.is_empty() || rest.contains('/') || rest.contains('?') || rest.contains('#') {
            return Err(OriginError::Malformed);
        }
        if rest.contains('@') {
            return Err(OriginError::Malformed);
        }

        let (host, port) = parse_host_port(rest, scheme.default_port())?;
        Ok(Self { scheme, host, port })
    }

    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub fn host_eq_header(&self, host_header: &str) -> bool {
        let Ok((host, port)) = parse_host_port(host_header.trim(), self.scheme.default_port())
        else {
            return false;
        };
        hosts_match_with_optional_default_port(&self.host, self.port, &host, port, self.scheme)
    }

    pub fn serialized(&self) -> String {
        self.to_string()
    }
}

impl Scheme {
    fn default_port(self) -> u16 {
        match self {
            Scheme::Http => 80,
            Scheme::Https => 443,
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scheme = match self.scheme {
            Scheme::Http => "http",
            Scheme::Https => "https",
        };
        match &self.host {
            Host::Name(name) if self.port == self.scheme.default_port() => {
                write!(f, "{scheme}://{name}")
            }
            Host::Ip(IpAddr::V6(ip)) if self.port == self.scheme.default_port() => {
                write!(f, "{scheme}://[{ip}]")
            }
            Host::Ip(ip) if self.port == self.scheme.default_port() => {
                write!(f, "{scheme}://{ip}")
            }
            Host::Name(name) => write!(f, "{scheme}://{name}:{}", self.port),
            Host::Ip(IpAddr::V6(ip)) => write!(f, "{scheme}://[{ip}]:{}", self.port),
            Host::Ip(ip) => write!(f, "{scheme}://{ip}:{}", self.port),
        }
    }
}

/// Same-origin means the Origin host matches the request Host header.
/// Scheme is ignored because TLS often terminates at the reverse proxy.
pub fn origin_matches_host(origin: &Origin, host_header: &str) -> bool {
    origin.host_eq_header(host_header)
}

pub fn origin_allowed(origin: &Origin, host_header: Option<&str>, allowlist: &[Origin]) -> bool {
    if allowlist.iter().any(|allowed| allowed == origin) {
        return true;
    }
    host_header.is_some_and(|host| origin_matches_host(origin, host))
}

fn hosts_match_with_optional_default_port(
    origin_host: &Host,
    origin_port: u16,
    header_host: &Host,
    header_port: u16,
    scheme: Scheme,
) -> bool {
    if origin_host != header_host {
        return false;
    }
    if origin_port == header_port {
        return true;
    }
    is_default_port(scheme, origin_port) && is_default_port(scheme, header_port)
}

fn is_default_port(scheme: Scheme, port: u16) -> bool {
    port == scheme.default_port()
}

fn parse_host_port(raw: &str, default_port: u16) -> Result<(Host, u16), OriginError> {
    if raw.is_empty() {
        return Err(OriginError::Malformed);
    }

    if let Some(rest) = raw.strip_prefix('[') {
        let (ip_raw, after) = rest.split_once(']').ok_or(OriginError::Malformed)?;
        let ip: Ipv6Addr = ip_raw.parse().map_err(|_| OriginError::Malformed)?;
        let port = if after.is_empty() {
            default_port
        } else {
            let port_raw = after.strip_prefix(':').ok_or(OriginError::Malformed)?;
            parse_port(port_raw)?
        };
        return Ok((Host::Ip(IpAddr::V6(ip)), port));
    }

    if raw.bytes().filter(|b| *b == b':').count() > 1 {
        let ip: Ipv6Addr = raw.parse().map_err(|_| OriginError::Malformed)?;
        return Ok((Host::Ip(IpAddr::V6(ip)), default_port));
    }

    let (host_raw, port) = match raw.rsplit_once(':') {
        Some((host, port_raw))
            if !host.is_empty() && port_raw.chars().all(|c| c.is_ascii_digit()) =>
        {
            (host, parse_port(port_raw)?)
        }
        Some(_) => return Err(OriginError::Malformed),
        None => (raw, default_port),
    };

    if let Ok(ip) = host_raw.parse::<Ipv4Addr>() {
        return Ok((Host::Ip(IpAddr::V4(ip)), port));
    }

    let name = host_raw.to_ascii_lowercase();
    if !is_valid_hostname(&name) {
        return Err(OriginError::Malformed);
    }
    Ok((Host::Name(name), port))
}

fn parse_port(raw: &str) -> Result<u16, OriginError> {
    let port: u16 = raw.parse().map_err(|_| OriginError::Malformed)?;
    if port == 0 {
        return Err(OriginError::Malformed);
    }
    Ok(port)
}

fn is_valid_hostname(name: &str) -> bool {
    if name.is_empty() || name.len() > 253 || name.starts_with('.') || name.ends_with('.') {
        return false;
    }
    name.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_https_origin_and_strips_default_port() {
        let origin = Origin::parse("https://Coup.Example:443").unwrap();
        assert_eq!(origin.serialized(), "https://coup.example");
    }

    #[test]
    fn rejects_null_and_path() {
        assert_eq!(Origin::parse("null"), Err(OriginError::Null));
        assert_eq!(
            Origin::parse("https://coup.example/ws"),
            Err(OriginError::Malformed)
        );
    }

    #[test]
    fn same_host_ignores_scheme_behind_tls_proxy() {
        let origin = Origin::parse("https://coup.example").unwrap();
        assert!(origin_matches_host(&origin, "coup.example"));
        assert!(origin_matches_host(&origin, "coup.example:443"));
        assert!(!origin_matches_host(&origin, "evil.example"));
    }

    #[test]
    fn allowlist_accepts_explicit_origin() {
        let origin = Origin::parse("https://play.coup.example").unwrap();
        let allowed = Origin::parse("https://play.coup.example").unwrap();
        assert!(origin_allowed(&origin, Some("internal:3456"), &[allowed]));
    }
}
