mod common;

use common::spawn;
use coup_hardening::{CONTENT_SECURITY_POLICY, STRICT_TRANSPORT_SECURITY};

#[tokio::test]
async fn health_response_carries_strict_browser_headers() {
    let server = spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/health", server.http_base))
        .send()
        .await
        .expect("health request");

    assert_eq!(response.status(), 200);
    let headers = response.headers();
    assert_eq!(
        headers.get("content-security-policy").unwrap(),
        CONTENT_SECURITY_POLICY
    );
    assert_eq!(
        headers.get("strict-transport-security").unwrap(),
        STRICT_TRANSPORT_SECURITY
    );
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(headers.get("x-frame-options").unwrap(), "DENY");
    assert_eq!(headers.get("referrer-policy").unwrap(), "no-referrer");
    assert_eq!(
        headers.get("cross-origin-opener-policy").unwrap(),
        "same-origin"
    );
    assert_eq!(
        headers.get("cross-origin-resource-policy").unwrap(),
        "same-origin"
    );
    assert!(headers.get("permissions-policy").is_some());
    assert!(!CONTENT_SECURITY_POLICY.contains("unsafe-inline"));
    assert!(!CONTENT_SECURITY_POLICY.contains("unsafe-eval"));
}

#[tokio::test]
async fn forbidden_origin_responses_still_carry_security_headers() {
    let server = spawn().await;
    let response = reqwest::Client::new()
        .post(format!("{}/health", server.http_base))
        .header("origin", "https://evil.test")
        .send()
        .await
        .expect("cross-origin post");

    assert_eq!(response.status(), 403);
    assert_eq!(
        response.headers().get("content-security-policy").unwrap(),
        CONTENT_SECURITY_POLICY
    );
    assert_eq!(
        response.headers().get("strict-transport-security").unwrap(),
        STRICT_TRANSPORT_SECURITY
    );
}
