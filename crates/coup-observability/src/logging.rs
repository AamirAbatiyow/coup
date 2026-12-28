use crate::config::{Config, LogFormat};
use std::sync::Once;
use tracing_subscriber::EnvFilter;

static INIT: Once = Once::new();

pub fn init_tracing(config: &Config) {
    INIT.call_once(|| {
        let filter =
            EnvFilter::try_new(&config.rust_log).unwrap_or_else(|_| EnvFilter::new("info"));
        match config.log_format {
            LogFormat::Json => {
                tracing_subscriber::fmt()
                    .json()
                    .with_env_filter(filter)
                    .with_current_span(true)
                    .with_span_list(false)
                    .flatten_event(true)
                    .init();
            }
            LogFormat::Pretty => {
                tracing_subscriber::fmt()
                    .with_env_filter(filter)
                    .with_target(true)
                    .init();
            }
        }
    });
}
