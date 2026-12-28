use coup_server::{parse_bind, serve, ServerConfig};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "coup_server=info".into()),
        )
        .init();
    let addr = parse_bind();
    let listener = TcpListener::bind(addr).await.expect("bind");
    tracing::info!("coup-server listening on http://{addr}");
    serve(listener, ServerConfig::from_env())
        .await
        .expect("server");
}
