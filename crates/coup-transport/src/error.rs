use thiserror::Error;

use crate::ids::ClientId;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("{0} must be greater than zero")]
    ZeroDuration(&'static str),
    #[error("send_queue_capacity must be at least 1")]
    ZeroQueue,
    #[error("max_payload_bytes must be at least 1")]
    ZeroPayload,
    #[error("max_write_buffer_size must be greater than write_buffer_size")]
    WriteBuffer,
}

#[derive(Debug, Error, Clone, Copy, Eq, PartialEq)]
pub enum SendError {
    #[error("client {0} is not connected")]
    UnknownClient(ClientId),
    #[error("client {0} send queue is full")]
    QueueFull(ClientId),
    #[error("client {0} is closed")]
    Closed(ClientId),
    #[error("payload exceeds max_payload_bytes")]
    PayloadTooLarge,
}

#[derive(Debug, Error)]
pub enum TransportError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
