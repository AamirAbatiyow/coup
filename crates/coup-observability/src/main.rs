use coup_observability::config::Config;
use coup_observability::serve;
use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::ExitCode;
use std::time::Duration;

#[tokio::main]
async fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    if matches!(args.next().as_deref(), Some("healthcheck")) {
        return healthcheck();
    }

    match Config::from_env() {
        Ok(config) => match serve(config).await {
            Ok(_) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("coup-server failed: {err}");
                ExitCode::from(1)
            }
        },
        Err(err) => {
            eprintln!("invalid config: {err}");
            ExitCode::from(2)
        }
    }
}

fn healthcheck() -> ExitCode {
    let addr = env::var("COUP_BIND").unwrap_or_else(|_| {
        env::var("PORT")
            .map(|port| format!("127.0.0.1:{port}"))
            .unwrap_or_else(|_| "127.0.0.1:8080".into())
    });
    let addr = addr.replace("0.0.0.0", "127.0.0.1");
    match probe(&addr) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("healthcheck failed: {err}");
            ExitCode::from(1)
        }
    }
}

fn probe(addr: &str) -> anyhow::Result<()> {
    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf)?;
    if buf.contains("200") && buf.contains("ok") {
        Ok(())
    } else {
        anyhow::bail!("unexpected health response")
    }
}
