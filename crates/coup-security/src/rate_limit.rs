use std::collections::HashMap;
use std::time::Instant;

use crate::config::TokenBucketConfig;

#[derive(Debug, Clone)]
struct Bucket {
    tokens: f64,
    last: Instant,
}

#[derive(Debug)]
pub struct KeyedRateLimiter {
    buckets: HashMap<String, Bucket>,
    capacity: f64,
    refill_per_sec: f64,
}

impl KeyedRateLimiter {
    pub fn new(config: &TokenBucketConfig) -> Self {
        Self {
            buckets: HashMap::new(),
            capacity: config.capacity,
            refill_per_sec: config.refill_per_sec,
        }
    }

    pub fn try_acquire(&mut self, key: &str, now: Instant) -> bool {
        let bucket = self.buckets.entry(key.to_string()).or_insert(Bucket {
            tokens: self.capacity,
            last: now,
        });
        let elapsed = now.saturating_duration_since(bucket.last).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * self.refill_per_sec).min(self.capacity);
        bucket.last = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn burst_then_block_until_refill() {
        let mut limiter = KeyedRateLimiter::new(&TokenBucketConfig::new(2.0, 1.0));
        let t0 = Instant::now();
        assert!(limiter.try_acquire("1.1.1.1", t0));
        assert!(limiter.try_acquire("1.1.1.1", t0));
        assert!(!limiter.try_acquire("1.1.1.1", t0));
        assert!(limiter.try_acquire("1.1.1.1", t0 + Duration::from_secs(1)));
        assert!(limiter.try_acquire("8.8.8.8", t0));
    }
}
