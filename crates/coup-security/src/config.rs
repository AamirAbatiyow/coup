#[derive(Debug, Clone)]
pub struct TokenBucketConfig {
    pub capacity: f64,
    pub refill_per_sec: f64,
}

impl TokenBucketConfig {
    pub const fn new(capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            capacity,
            refill_per_sec,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SecurityConfig {
    pub max_frame_bytes: usize,
    pub max_json_depth: usize,
    pub allowed_origins: Vec<String>,
    pub require_origin: bool,
    pub ip_connect: TokenBucketConfig,
    pub ip_message: TokenBucketConfig,
    pub session_message: TokenBucketConfig,
    pub room_code_len: usize,
    pub session_token_bytes: usize,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            max_frame_bytes: 8 * 1024,
            max_json_depth: 8,
            allowed_origins: vec!["http://127.0.0.1".into(), "http://localhost".into()],
            require_origin: true,
            ip_connect: TokenBucketConfig::new(20.0, 5.0),
            ip_message: TokenBucketConfig::new(40.0, 20.0),
            session_message: TokenBucketConfig::new(20.0, 10.0),
            room_code_len: 6,
            session_token_bytes: 32,
        }
    }
}

impl SecurityConfig {
    pub fn for_tests() -> Self {
        Self {
            max_frame_bytes: 4 * 1024,
            max_json_depth: 8,
            allowed_origins: vec!["http://127.0.0.1".into(), "http://localhost".into()],
            require_origin: true,
            ip_connect: TokenBucketConfig::new(8.0, 1.0),
            ip_message: TokenBucketConfig::new(30.0, 15.0),
            session_message: TokenBucketConfig::new(16.0, 8.0),
            room_code_len: 6,
            session_token_bytes: 32,
        }
    }

    pub fn allow_origin(&mut self, origin: impl Into<String>) {
        let origin = origin.into();
        if !self.allowed_origins.iter().any(|item| item == &origin) {
            self.allowed_origins.push(origin);
        }
    }
}
