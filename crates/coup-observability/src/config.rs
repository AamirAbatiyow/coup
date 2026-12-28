use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotBackend {
    Memory,
    Sqlite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogFormat {
    Json,
    Pretty,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub snapshot_backend: SnapshotBackend,
    pub snapshot_path: PathBuf,
    pub drain_timeout: Duration,
    pub log_format: LogFormat,
    pub rust_log: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let bind = bind_addr()?;
        let snapshot_backend = match env_or("COUP_SNAPSHOT_STORE", "sqlite")
            .to_ascii_lowercase()
            .as_str()
        {
            "memory" => SnapshotBackend::Memory,
            "sqlite" => SnapshotBackend::Sqlite,
            other => anyhow::bail!("COUP_SNAPSHOT_STORE must be memory or sqlite, got {other}"),
        };
        let snapshot_path = PathBuf::from(env_or("COUP_SNAPSHOT_PATH", "data/rooms.db"));
        let drain_secs: u64 = env_or("COUP_DRAIN_TIMEOUT_SECS", "15").parse()?;
        let log_format = match env_or("COUP_LOG_FORMAT", "json")
            .to_ascii_lowercase()
            .as_str()
        {
            "json" => LogFormat::Json,
            "pretty" => LogFormat::Pretty,
            other => anyhow::bail!("COUP_LOG_FORMAT must be json or pretty, got {other}"),
        };
        Ok(Self {
            bind,
            snapshot_backend,
            snapshot_path,
            drain_timeout: Duration::from_secs(drain_secs.max(1)),
            log_format,
            rust_log: env_or("RUST_LOG", "info"),
        })
    }

    pub fn for_test(bind: SocketAddr, snapshot_path: PathBuf) -> Self {
        Self {
            bind,
            snapshot_backend: SnapshotBackend::Sqlite,
            snapshot_path,
            drain_timeout: Duration::from_secs(5),
            log_format: LogFormat::Pretty,
            rust_log: "warn".into(),
        }
    }
}

fn bind_addr() -> anyhow::Result<SocketAddr> {
    if let Ok(bind) = env::var("COUP_BIND") {
        return Ok(bind.parse()?);
    }
    if let Ok(port) = env::var("PORT") {
        return Ok(format!("0.0.0.0:{port}").parse()?);
    }
    Ok("0.0.0.0:8080".parse()?)
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_uses_sqlite_defaults() {
        let cfg = Config::for_test("127.0.0.1:0".parse().unwrap(), PathBuf::from("x.db"));
        assert_eq!(cfg.snapshot_backend, SnapshotBackend::Sqlite);
        assert_eq!(cfg.drain_timeout, Duration::from_secs(5));
    }
}
