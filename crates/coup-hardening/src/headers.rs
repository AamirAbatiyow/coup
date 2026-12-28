use http::{HeaderMap, HeaderName, HeaderValue};

pub const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'; upgrade-insecure-requests";
pub const STRICT_TRANSPORT_SECURITY: &str = "max-age=63072000; includeSubDomains; preload";
pub const PERMISSIONS_POLICY: &str = "accelerometer=(), camera=(), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), payment=(), usb=()";

#[derive(Clone, Debug)]
pub struct HeaderPolicy {
    pub hsts: bool,
}

impl HeaderPolicy {
    pub fn apply(&self, headers: &mut HeaderMap) {
        insert(headers, "content-security-policy", CONTENT_SECURITY_POLICY);
        insert(headers, "x-content-type-options", "nosniff");
        insert(headers, "x-frame-options", "DENY");
        insert(headers, "referrer-policy", "no-referrer");
        insert(headers, "permissions-policy", PERMISSIONS_POLICY);
        insert(headers, "cross-origin-opener-policy", "same-origin");
        insert(headers, "cross-origin-resource-policy", "same-origin");
        insert(headers, "x-permitted-cross-domain-policies", "none");
        insert(headers, "x-dns-prefetch-control", "off");
        if self.hsts {
            insert(
                headers,
                "strict-transport-security",
                STRICT_TRANSPORT_SECURITY,
            );
        }
        headers.remove("server");
        headers.remove("x-powered-by");
    }
}

fn insert(headers: &mut HeaderMap, name: &'static str, value: &'static str) {
    headers.insert(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_policy_sets_csp_and_optional_hsts() {
        let mut headers = HeaderMap::new();
        HeaderPolicy { hsts: true }.apply(&mut headers);
        assert_eq!(
            headers.get("content-security-policy").unwrap(),
            CONTENT_SECURITY_POLICY
        );
        assert_eq!(
            headers.get("strict-transport-security").unwrap(),
            STRICT_TRANSPORT_SECURITY
        );
        assert!(!CONTENT_SECURITY_POLICY.contains("unsafe-inline"));
        assert!(!CONTENT_SECURITY_POLICY.contains("unsafe-eval"));
        assert!(CONTENT_SECURITY_POLICY.contains("frame-ancestors 'none'"));
    }

    #[test]
    fn hsts_can_be_disabled_for_plain_http_dev() {
        let mut headers = HeaderMap::new();
        HeaderPolicy { hsts: false }.apply(&mut headers);
        assert!(headers.get("strict-transport-security").is_none());
        assert!(headers.get("content-security-policy").is_some());
    }
}
