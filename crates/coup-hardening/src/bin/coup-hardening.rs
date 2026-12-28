use std::net::SocketAddr;

use coup_hardening::{hardened_router, HardeningConfig};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let config = HardeningConfig::from_env().unwrap_or_else(|err| {
        eprintln!("invalid hardening config: {err}");
        std::process::exit(1);
    });
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = std::env::var("PORT").unwrap_or_else(|_| "3456".to_string());
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .unwrap_or_else(|_| panic!("invalid HOST/PORT `{host}:{port}`"));

    let listener = TcpListener::bind(addr)
        .await
        .unwrap_or_else(|err| panic!("bind {addr}: {err}"));
    println!("coup-hardening listening on http://{addr}");
    axum::serve(
        listener,
        hardened_router(config).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("server");
}
