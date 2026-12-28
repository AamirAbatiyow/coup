use std::net::SocketAddr;
use std::time::Duration;

use crate::error::ConfigError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverflowPolicy {
    Reject,
    DropOldest,
    Disconnect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompressionPolicy {
    Off,
    PerMessage { min_bytes: usize },
}

#[derive(Clone, Debug)]
pub struct TransportConfig {
    pub bind: SocketAddr,
    pub ping_interval: Duration,
    pub pong_timeout: Duration,
    pub disconnect_grace: Duration,
    pub send_queue_capacity: usize,
    pub overflow: OverflowPolicy,
    pub compression: CompressionPolicy,
    pub max_payload_bytes: usize,
    pub write_buffer_size: usize,
    pub max_write_buffer_size: usize,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], 0)),
            ping_interval: Duration::from_secs(10),
            pong_timeout: Duration::from_secs(10),
            disconnect_grace: Duration::from_secs(15),
            send_queue_capacity: 32,
            overflow: OverflowPolicy::Reject,
            compression: CompressionPolicy::Off,
            max_payload_bytes: 64 * 1024,
            write_buffer_size: 16 * 1024,
            max_write_buffer_size: 256 * 1024,
        }
    }
}

impl TransportConfig {
    pub fn for_tests() -> Self {
        Self {
            ping_interval: Duration::from_millis(80),
            pong_timeout: Duration::from_millis(80),
            disconnect_grace: Duration::from_millis(250),
            send_queue_capacity: 4,
            overflow: OverflowPolicy::Reject,
            compression: CompressionPolicy::Off,
            max_payload_bytes: 128 * 1024,
            write_buffer_size: 4 * 1024,
            max_write_buffer_size: 256 * 1024,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.ping_interval.is_zero() {
            return Err(ConfigError::ZeroDuration("ping_interval"));
        }
        if self.pong_timeout.is_zero() {
            return Err(ConfigError::ZeroDuration("pong_timeout"));
        }
        if self.send_queue_capacity == 0 {
            return Err(ConfigError::ZeroQueue);
        }
        if self.max_payload_bytes == 0 {
            return Err(ConfigError::ZeroPayload);
        }
        if self.max_write_buffer_size <= self.write_buffer_size {
            return Err(ConfigError::WriteBuffer);
        }
        Ok(())
    }
}
