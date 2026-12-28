mod common;

use std::time::Duration;

use common::{spawn, spawn_with, ws_request};
use coup_hardening::HardeningConfig;

#[tokio::test]
async fn per_ip_http_cap_returns_429() {
    let mut config = HardeningConfig::for_tests();
    config.caps.max_http_per_ip = 2;
    config.trusted_proxies.clear();
    let server = spawn_with(config).await;
    let client = reqwest::Client::new();

    let first = client.get(format!("{}/slow", server.http_base));
    let second = client.get(format!("{}/slow", server.http_base));
    let third = client.get(format!("{}/slow", server.http_base));

    let (a, b, c) = tokio::join!(first.send(), second.send(), third.send());
    let statuses = [
        a.expect("first").status().as_u16(),
        b.expect("second").status().as_u16(),
        c.expect("third").status().as_u16(),
    ];
    let too_many = statuses.iter().filter(|status| **status == 429).count();
    let ok = statuses.iter().filter(|status| **status == 200).count();
    assert_eq!(ok, 2, "statuses were {statuses:?}");
    assert_eq!(too_many, 1, "statuses were {statuses:?}");
}

#[tokio::test]
async fn spoofed_forwarded_for_cannot_bypass_caps_from_untrusted_peer() {
    let mut config = HardeningConfig::for_tests();
    config.caps.max_http_per_ip = 1;
    config.trusted_proxies.clear();
    let server = spawn_with(config).await;
    let client = reqwest::Client::new();

    let hold_client = client.clone();
    let hold_url = format!("{}/slow", server.http_base);
    let hold = tokio::spawn(async move {
        hold_client
            .get(hold_url)
            .header("x-forwarded-for", "198.51.100.10")
            .send()
            .await
    });
    tokio::time::sleep(Duration::from_millis(80)).await;
    let spoofed = client
        .get(format!("{}/slow", server.http_base))
        .header("x-forwarded-for", "198.51.100.11")
        .send()
        .await
        .expect("spoofed request");
    let held = hold
        .await
        .expect("join held request")
        .expect("held request");

    assert_eq!(held.status(), 200);
    assert_eq!(spoofed.status(), 429);
}

#[tokio::test]
async fn per_ip_websocket_cap_returns_429() {
    let mut config = HardeningConfig::for_tests();
    config.caps.max_ws_per_ip = 1;
    config.trusted_proxies.clear();
    let server = spawn_with(config).await;

    let first = ws_request(&server.ws_url, Some("https://coup.test"));
    let (_socket, response) = tokio_tungstenite::connect_async(first)
        .await
        .expect("first websocket");
    assert_eq!(response.status(), 101);

    let second = ws_request(&server.ws_url, Some("https://coup.test"));
    let err = tokio_tungstenite::connect_async(second)
        .await
        .expect_err("second websocket must hit the cap");
    let message = err.to_string();
    assert!(
        message.contains("429") || message.contains("Too Many"),
        "expected 429, got {message}"
    );
}

#[tokio::test]
async fn default_spawn_still_serves_health() {
    let server = spawn().await;
    let response = reqwest::get(format!("{}/health", server.http_base))
        .await
        .expect("health");
    assert_eq!(response.status(), 200);
}
