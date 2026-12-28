use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::client_ip::client_ip;
use crate::config::HardeningConfig;
use crate::guard::{check_request, is_websocket_upgrade, GuardReject};
use crate::headers::HeaderPolicy;
use crate::limits::{CapReject, IpCaps, WsGuard};

#[derive(Clone)]
pub struct HardeningState {
    pub config: HardeningConfig,
    pub caps: IpCaps,
    pub headers: HeaderPolicy,
}

impl HardeningState {
    pub fn new(config: HardeningConfig) -> Self {
        let caps = IpCaps::new(config.caps.clone());
        let headers = HeaderPolicy { hsts: config.hsts };
        Self {
            config,
            caps,
            headers,
        }
    }
}

pub async fn harden(
    State(state): State<Arc<HardeningState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut request: Request,
    next: Next,
) -> Response {
    let forwarded_for = header_str(request.headers(), "x-forwarded-for");
    let real_ip = header_str(request.headers(), "x-real-ip");
    let ip = client_ip(peer, forwarded_for, real_ip, &state.config.trusted_proxies);

    let websocket = is_websocket_upgrade(request.headers());
    if let Err(reject) = check_request(
        request.method(),
        request.headers(),
        websocket,
        &state.config,
    ) {
        return finish(&state, reject_response(reject));
    }

    if websocket {
        match state.caps.try_ws(ip) {
            Ok(guard) => {
                request.extensions_mut().insert(WsSlot::new(guard));
            }
            Err(reject) => return finish(&state, cap_response(reject)),
        }
        let response = next.run(request).await;
        return finish(&state, response);
    }

    let _http_guard = match state.caps.try_http(ip) {
        Ok(guard) => guard,
        Err(reject) => return finish(&state, cap_response(reject)),
    };
    let response = next.run(request).await;
    finish(&state, response)
}

/// Holds the per-IP WebSocket slot for the lifetime of the socket task.
///
/// `http::Extensions` requires `Clone`, so the guard lives behind a mutex and
/// moves into the upgrade task exactly once.
#[derive(Clone, Debug)]
pub struct WsSlot(Arc<Mutex<Option<WsGuard>>>);

impl WsSlot {
    fn new(guard: WsGuard) -> Self {
        Self(Arc::new(Mutex::new(Some(guard))))
    }

    pub fn take(&self) -> Option<WsGuard> {
        self.0.lock().expect("ws slot mutex").take()
    }
}

pub fn take_ws_slot(extensions: &http::Extensions) -> Option<WsGuard> {
    extensions.get::<WsSlot>().and_then(WsSlot::take)
}

fn finish(state: &HardeningState, mut response: Response) -> Response {
    state.headers.apply(response.headers_mut());
    response
}

fn reject_response(reject: GuardReject) -> Response {
    let (status, body) = match reject {
        GuardReject::MissingOrigin => (StatusCode::FORBIDDEN, "missing origin"),
        GuardReject::BadOrigin => (StatusCode::FORBIDDEN, "invalid origin"),
        GuardReject::CrossOrigin => (StatusCode::FORBIDDEN, "cross-origin websocket blocked"),
        GuardReject::CrossOriginMutation => (StatusCode::FORBIDDEN, "cross-origin request blocked"),
    };
    (status, body).into_response()
}

fn cap_response(reject: CapReject) -> Response {
    let body = match reject {
        CapReject::HttpPerIp => "too many connections from this address",
        CapReject::WsPerIp => "too many websocket connections from this address",
        CapReject::HttpGlobal => "server connection capacity reached",
        CapReject::WsGlobal => "server websocket capacity reached",
    };
    let mut response = (StatusCode::TOO_MANY_REQUESTS, body).into_response();
    response.headers_mut().insert(
        http::header::RETRY_AFTER,
        http::HeaderValue::from_static("1"),
    );
    response
}

fn header_str<'a>(headers: &'a http::HeaderMap, name: &'static str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}
