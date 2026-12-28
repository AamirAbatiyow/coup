//! Production boundary guards for the Coup HTTP and WebSocket server.
//!
//! Parse Origin, Host, and forwarded client IPs once, then enforce CSP, HSTS,
//! cross-origin WebSocket checks, and per-IP caps.

mod app;
mod client_ip;
mod config;
mod guard;
mod headers;
mod limits;
mod middleware;
mod origin;

pub use app::hardened_router;
pub use client_ip::{client_ip, parse_trusted_proxies};
pub use config::{ConfigError, DeployEnv, HardeningConfig};
pub use guard::{check_request, is_websocket_upgrade, GuardReject};
pub use headers::{HeaderPolicy, CONTENT_SECURITY_POLICY, STRICT_TRANSPORT_SECURITY};
pub use limits::{CapConfig, CapReject, HttpGuard, IpCaps, WsGuard};
pub use middleware::{harden, take_ws_slot, HardeningState, WsSlot};
pub use origin::{origin_allowed, origin_matches_host, Origin, OriginError};
