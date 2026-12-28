use tokio::time::Instant;

use crate::config::TransportConfig;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LeaveReason {
    PeerClosed,
    HeartbeatTimeout,
    GraceExpired,
    SlowConsumer,
    Protocol,
    Replaced,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GraceCause {
    MissedPong,
    SocketDrop,
}

#[derive(Clone, Debug)]
pub(crate) enum SessionPhase {
    Live {
        last_seen: Instant,
        ping_sent_at: Option<Instant>,
        ping_nonce: u64,
    },
    Grace {
        since: Instant,
        cause: GraceCause,
        ping_nonce: u64,
    },
    Closed {
        reason: LeaveReason,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionTick {
    Idle,
    SendPing { nonce: u64 },
    EnterGrace { cause: GraceCause },
    Close { reason: LeaveReason },
}

impl SessionPhase {
    pub(crate) fn live(now: Instant) -> Self {
        Self::Live {
            last_seen: now,
            ping_sent_at: None,
            ping_nonce: 1,
        }
    }

    pub(crate) fn on_pong(&mut self, nonce: u64, now: Instant) {
        match self {
            Self::Live {
                last_seen,
                ping_sent_at,
                ping_nonce,
            } if *ping_nonce == nonce || ping_sent_at.is_none() => {
                *last_seen = now;
                *ping_sent_at = None;
            }
            Self::Grace {
                cause: GraceCause::MissedPong,
                ping_nonce,
                ..
            } if *ping_nonce == nonce => {
                *self = Self::Live {
                    last_seen: now,
                    ping_sent_at: None,
                    ping_nonce: nonce.wrapping_add(1),
                };
            }
            _ => {}
        }
    }

    pub(crate) fn on_socket_drop(&mut self, now: Instant) {
        if matches!(self, Self::Closed { .. }) {
            return;
        }
        let ping_nonce = self.ping_nonce();
        *self = Self::Grace {
            since: now,
            cause: GraceCause::SocketDrop,
            ping_nonce,
        };
    }

    pub(crate) fn on_resume(&mut self, now: Instant) {
        *self = Self::live(now);
    }

    pub(crate) fn tick(&mut self, now: Instant, config: &TransportConfig) -> SessionTick {
        match self {
            Self::Live {
                last_seen,
                ping_sent_at,
                ping_nonce,
            } => {
                if let Some(sent) = *ping_sent_at {
                    if now.saturating_duration_since(sent) >= config.pong_timeout {
                        let nonce = *ping_nonce;
                        *self = Self::Grace {
                            since: now,
                            cause: GraceCause::MissedPong,
                            ping_nonce: nonce,
                        };
                        return SessionTick::EnterGrace {
                            cause: GraceCause::MissedPong,
                        };
                    }
                    SessionTick::Idle
                } else if now.saturating_duration_since(*last_seen) >= config.ping_interval {
                    let nonce = *ping_nonce;
                    *ping_sent_at = Some(now);
                    SessionTick::SendPing { nonce }
                } else {
                    SessionTick::Idle
                }
            }
            Self::Grace { since, cause, .. } => {
                if now.saturating_duration_since(*since) >= config.disconnect_grace {
                    let reason = match cause {
                        GraceCause::MissedPong => LeaveReason::HeartbeatTimeout,
                        GraceCause::SocketDrop => LeaveReason::GraceExpired,
                    };
                    *self = Self::Closed { reason };
                    SessionTick::Close { reason }
                } else {
                    SessionTick::Idle
                }
            }
            Self::Closed { reason } => SessionTick::Close { reason: *reason },
        }
    }

    pub(crate) fn ping_nonce(&self) -> u64 {
        match self {
            Self::Live { ping_nonce, .. } | Self::Grace { ping_nonce, .. } => *ping_nonce,
            Self::Closed { .. } => 0,
        }
    }

    pub(crate) fn bump_nonce(&mut self) {
        if let Self::Live { ping_nonce, .. } = self {
            *ping_nonce = ping_nonce.wrapping_add(1);
        }
    }
}

pub(crate) fn ping_payload(nonce: u64) -> [u8; 8] {
    nonce.to_be_bytes()
}

pub(crate) fn nonce_from_pong(payload: &[u8]) -> Option<u64> {
    let bytes: [u8; 8] = payload.try_into().ok()?;
    Some(u64::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn cfg() -> TransportConfig {
        TransportConfig {
            ping_interval: Duration::from_millis(50),
            pong_timeout: Duration::from_millis(40),
            disconnect_grace: Duration::from_millis(70),
            ..TransportConfig::for_tests()
        }
    }

    #[test]
    fn late_pong_inside_grace_restores_live() {
        let config = cfg();
        let start = Instant::now();
        let mut phase = SessionPhase::live(start);
        assert_eq!(
            phase.tick(start + config.ping_interval, &config),
            SessionTick::SendPing { nonce: 1 }
        );
        assert_eq!(
            phase.tick(start + config.ping_interval + config.pong_timeout, &config),
            SessionTick::EnterGrace {
                cause: GraceCause::MissedPong
            }
        );
        phase.on_pong(1, start + config.ping_interval + config.pong_timeout);
        assert!(matches!(phase, SessionPhase::Live { .. }));
    }

    #[test]
    fn missed_pong_past_grace_closes() {
        let config = cfg();
        let start = Instant::now();
        let mut phase = SessionPhase::live(start);
        let _ = phase.tick(start + config.ping_interval, &config);
        let missed = start + config.ping_interval + config.pong_timeout;
        let _ = phase.tick(missed, &config);
        assert_eq!(
            phase.tick(missed + config.disconnect_grace, &config),
            SessionTick::Close {
                reason: LeaveReason::HeartbeatTimeout
            }
        );
    }

    #[test]
    fn socket_drop_waits_for_reconnect_grace() {
        let config = cfg();
        let start = Instant::now();
        let mut phase = SessionPhase::live(start);
        phase.on_socket_drop(start);
        assert_eq!(
            phase.tick(start + config.disconnect_grace / 2, &config),
            SessionTick::Idle
        );
        phase.on_resume(start + config.disconnect_grace / 2);
        assert!(matches!(phase, SessionPhase::Live { .. }));
        phase.on_socket_drop(start + config.disconnect_grace);
        assert_eq!(
            phase.tick(
                start + config.disconnect_grace + config.disconnect_grace,
                &config
            ),
            SessionTick::Close {
                reason: LeaveReason::GraceExpired
            }
        );
    }
}
