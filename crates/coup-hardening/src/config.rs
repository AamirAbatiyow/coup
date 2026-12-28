use std::env;
use std::net::IpAddr;

use ipnet::IpNet;

use crate::limits::CapConfig;
use crate::origin::{Origin, OriginError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeployEnv {
    Development,
    Production,
}

#[derive(Clone, Debug)]
pub struct HardeningConfig {
    pub env: DeployEnv,
    pub allowed_origins: Vec<Origin>,
    pub trusted_proxies: Vec<IpNet>,
    pub caps: CapConfig,
    pub hsts: bool,
    pub require_ws_origin: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Origin(#[from] OriginError),
}

impl HardeningConfig {
    pub fn development() -> Self {
        Self {
            env: DeployEnv::Development,
            allowed_origins: vec![
                Origin::parse("http://127.0.0.1:3456").expect("static origin"),
                Origin::parse("http://localhost:3456").expect("static origin"),
            ],
            trusted_proxies: default_trusted_proxies(),
            caps: CapConfig::default(),
            hsts: false,
            require_ws_origin: false,
        }
    }

    pub fn production() -> Self {
        Self {
            env: DeployEnv::Production,
            allowed_origins: Vec::new(),
            trusted_proxies: default_trusted_proxies(),
            caps: CapConfig::default(),
            hsts: true,
            require_ws_origin: true,
        }
    }

    pub fn for_tests() -> Self {
        Self {
            env: DeployEnv::Production,
            allowed_origins: vec![Origin::parse("https://coup.test").expect("static origin")],
            trusted_proxies: default_trusted_proxies(),
            caps: CapConfig {
                max_http_per_ip: 4,
                max_ws_per_ip: 2,
                max_http_global: 32,
                max_ws_global: 16,
            },
            hsts: true,
            require_ws_origin: true,
        }
    }

    pub fn from_env() -> Result<Self, ConfigError> {
        let env = match env::var("COUP_ENV")
            .unwrap_or_else(|_| "development".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "production" | "prod" => DeployEnv::Production,
            "development" | "dev" | "test" => DeployEnv::Development,
            other => {
                return Err(ConfigError::Message(format!(
                    "COUP_ENV must be development or production, got `{other}`"
                )))
            }
        };

        let mut config = match env {
            DeployEnv::Production => Self::production(),
            DeployEnv::Development => Self::development(),
        };

        if let Ok(raw) = env::var("COUP_ALLOWED_ORIGINS") {
            config.allowed_origins = parse_origins(&raw)?;
        }
        if let Ok(raw) = env::var("COUP_TRUSTED_PROXIES") {
            config.trusted_proxies =
                crate::client_ip::parse_trusted_proxies(&raw).map_err(ConfigError::Message)?;
        }
        if let Ok(raw) = env::var("COUP_MAX_INFLIGHT_PER_IP") {
            config.caps.max_http_per_ip = parse_u32("COUP_MAX_INFLIGHT_PER_IP", &raw)?;
        }
        if let Ok(raw) = env::var("COUP_MAX_WS_PER_IP") {
            config.caps.max_ws_per_ip = parse_u32("COUP_MAX_WS_PER_IP", &raw)?;
        }
        if let Ok(raw) = env::var("COUP_HSTS") {
            config.hsts = parse_bool("COUP_HSTS", &raw)?;
        }
        if let Ok(raw) = env::var("COUP_REQUIRE_WS_ORIGIN") {
            config.require_ws_origin = parse_bool("COUP_REQUIRE_WS_ORIGIN", &raw)?;
        }

        if config.env == DeployEnv::Production && config.allowed_origins.is_empty() {
            return Err(ConfigError::Message(
                "production requires COUP_ALLOWED_ORIGINS".to_string(),
            ));
        }
        Ok(config)
    }
}

pub fn default_trusted_proxies() -> Vec<IpNet> {
    vec![
        IpNet::from(IpAddr::from([127, 0, 0, 1])),
        IpNet::from("::1".parse::<IpAddr>().expect("loopback v6")),
    ]
}

fn parse_origins(raw: &str) -> Result<Vec<Origin>, ConfigError> {
    let mut origins = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        origins.push(Origin::parse(part)?);
    }
    Ok(origins)
}

fn parse_u32(name: &str, raw: &str) -> Result<u32, ConfigError> {
    raw.parse::<u32>().map_err(|_| {
        ConfigError::Message(format!("{name} must be an unsigned integer, got `{raw}`"))
    })
}

fn parse_bool(name: &str, raw: &str) -> Result<bool, ConfigError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(ConfigError::Message(format!(
            "{name} must be true or false, got `{raw}`"
        ))),
    }
}
