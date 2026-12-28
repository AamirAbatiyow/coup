use coup_server::{serve_forever, ServerOptions};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    if let Err(error) = serve_forever(ServerOptions::default()).await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
