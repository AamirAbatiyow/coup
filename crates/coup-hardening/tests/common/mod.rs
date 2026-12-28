use std::net::SocketAddr;

use coup_hardening::{hardened_router, HardeningConfig};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::Request;

#[allow(dead_code)]
pub struct TestServer {
    pub http_base: String,
    pub ws_url: String,
}

pub async fn spawn() -> TestServer {
    spawn_with(HardeningConfig::for_tests()).await
}

pub async fn spawn_with(config: HardeningConfig) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test listener");
    let addr = listener.local_addr().expect("local addr");
    tokio::spawn(async move {
        axum::serve(
            listener,
            hardened_router(config).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .expect("test server");
    });
    TestServer {
        http_base: format!("http://{addr}"),
        ws_url: format!("ws://{addr}/ws"),
    }
}

#[allow(dead_code)]
pub fn ws_request(url: &str, origin: Option<&str>) -> Request<()> {
    let mut request = url.into_client_request().expect("ws request");
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("Origin", origin.parse().expect("origin header"));
    }
    request
}
