use http::{header, HeaderMap, Method};

use crate::config::HardeningConfig;
use crate::origin::{origin_allowed, Origin};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GuardReject {
    MissingOrigin,
    BadOrigin,
    CrossOrigin,
    CrossOriginMutation,
}

/// Browser CSRF / cross-site WebSocket hijack check.
///
/// A present Origin must parse and must be same-host or allowlisted.
/// Production WebSocket upgrades also reject a missing Origin, because
/// browsers always send one.
pub fn check_request(
    method: &Method,
    headers: &HeaderMap,
    is_websocket: bool,
    config: &HardeningConfig,
) -> Result<(), GuardReject> {
    let origin_raw = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());

    match origin_raw {
        Some(raw) => {
            let origin = Origin::parse(raw).map_err(|_| GuardReject::BadOrigin)?;
            if origin_allowed(&origin, host, &config.allowed_origins) {
                Ok(())
            } else if is_websocket {
                Err(GuardReject::CrossOrigin)
            } else if is_mutation(method) {
                Err(GuardReject::CrossOriginMutation)
            } else {
                Ok(())
            }
        }
        None => {
            if is_websocket && config.require_ws_origin {
                Err(GuardReject::MissingOrigin)
            } else if is_mutation(method) && config.require_ws_origin {
                check_referer(headers, config)
            } else {
                Ok(())
            }
        }
    }
}

pub fn is_websocket_upgrade(headers: &HeaderMap) -> bool {
    let upgrade = headers
        .get(header::UPGRADE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    upgrade.eq_ignore_ascii_case("websocket")
}

fn is_mutation(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

fn check_referer(headers: &HeaderMap, config: &HardeningConfig) -> Result<(), GuardReject> {
    let Some(referer) = headers
        .get(header::REFERER)
        .and_then(|value| value.to_str().ok())
    else {
        return Err(GuardReject::MissingOrigin);
    };
    let origin = origin_from_referer(referer).ok_or(GuardReject::BadOrigin)?;
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    if origin_allowed(&origin, host, &config.allowed_origins) {
        Ok(())
    } else {
        Err(GuardReject::CrossOriginMutation)
    }
}

fn origin_from_referer(referer: &str) -> Option<Origin> {
    let (scheme, rest) = referer.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    Origin::parse(&format!("{scheme}://{host}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::HardeningConfig;
    use http::HeaderValue;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(*name, HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn production_ws_rejects_missing_origin() {
        let config = HardeningConfig::for_tests();
        let headers = headers(&[("host", "coup.test")]);
        assert_eq!(
            check_request(&Method::GET, &headers, true, &config),
            Err(GuardReject::MissingOrigin)
        );
    }

    #[test]
    fn production_ws_rejects_foreign_origin() {
        let config = HardeningConfig::for_tests();
        let headers = headers(&[("host", "coup.test"), ("origin", "https://evil.test")]);
        assert_eq!(
            check_request(&Method::GET, &headers, true, &config),
            Err(GuardReject::CrossOrigin)
        );
    }

    #[test]
    fn allowlisted_origin_passes() {
        let config = HardeningConfig::for_tests();
        let headers = headers(&[("host", "127.0.0.1:3456"), ("origin", "https://coup.test")]);
        assert_eq!(check_request(&Method::GET, &headers, true, &config), Ok(()));
    }
}
