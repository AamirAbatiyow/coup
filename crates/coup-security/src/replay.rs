use std::collections::HashSet;

use crate::error::SecurityError;

#[derive(Debug, Default)]
pub struct ReplayGuard {
    seen: HashSet<String>,
}

impl ReplayGuard {
    pub fn accept(&mut self, command_id: &str) -> Result<(), SecurityError> {
        if command_id.is_empty() || command_id.len() > 64 {
            return Err(SecurityError::Malformed);
        }
        if !self.seen.insert(command_id.to_string()) {
            return Err(SecurityError::Replay);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicate_command_ids() {
        let mut guard = ReplayGuard::default();
        guard.accept("c1").unwrap();
        assert_eq!(guard.accept("c1"), Err(SecurityError::Replay));
        guard.accept("c2").unwrap();
    }
}
