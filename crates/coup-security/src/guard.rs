use std::sync::Mutex;
use std::time::Instant;

use serde_json::Value;

use crate::config::SecurityConfig;
use crate::error::SecurityError;
use crate::frame::{check_frame_size, parse_json_limited};
use crate::origin::check_origin;
use crate::rate_limit::KeyedRateLimiter;

pub struct InboundGuard {
    config: SecurityConfig,
    ip_connect: Mutex<KeyedRateLimiter>,
    ip_message: Mutex<KeyedRateLimiter>,
    session_message: Mutex<KeyedRateLimiter>,
}

impl InboundGuard {
    pub fn new(config: SecurityConfig) -> Self {
        Self {
            ip_connect: Mutex::new(KeyedRateLimiter::new(&config.ip_connect)),
            ip_message: Mutex::new(KeyedRateLimiter::new(&config.ip_message)),
            session_message: Mutex::new(KeyedRateLimiter::new(&config.session_message)),
            config,
        }
    }

    pub fn config(&self) -> &SecurityConfig {
        &self.config
    }

    pub fn check_handshake(&self, origin: Option<&str>, ip: &str) -> Result<(), SecurityError> {
        check_origin(
            origin,
            &self.config.allowed_origins,
            self.config.require_origin,
        )?;
        let mut limiter = self.ip_connect.lock().expect("ip connect limiter");
        if limiter.try_acquire(ip, Instant::now()) {
            Ok(())
        } else {
            Err(SecurityError::RateLimited)
        }
    }

    pub fn check_text_frame(
        &self,
        ip: &str,
        session_key: Option<&str>,
        text: &str,
    ) -> Result<Value, SecurityError> {
        check_frame_size(text.as_bytes(), self.config.max_frame_bytes)?;
        {
            let mut limiter = self.ip_message.lock().expect("ip message limiter");
            if !limiter.try_acquire(ip, Instant::now()) {
                return Err(SecurityError::RateLimited);
            }
        }
        if let Some(session) = session_key {
            let mut limiter = self.session_message.lock().expect("session limiter");
            if !limiter.try_acquire(session, Instant::now()) {
                return Err(SecurityError::RateLimited);
            }
        }
        parse_json_limited(text, self.config.max_json_depth)
    }
}
