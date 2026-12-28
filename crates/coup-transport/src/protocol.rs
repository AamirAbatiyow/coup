use serde::{Deserialize, Serialize};

use crate::ids::{ClientId, SessionToken};

#[derive(Debug, Serialize, Deserialize)]
pub struct Welcome {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "clientId")]
    pub client_id: u64,
    pub session: String,
    pub resumed: bool,
}

impl Welcome {
    pub fn new(client: ClientId, token: SessionToken, resumed: bool) -> Self {
        Self {
            kind: "welcome".to_string(),
            client_id: client.get(),
            session: token.to_hex(),
            resumed,
        }
    }

    pub fn parse(text: &str) -> Option<(ClientId, SessionToken, bool)> {
        let welcome: Welcome = serde_json::from_str(text).ok()?;
        if welcome.kind != "welcome" {
            return None;
        }
        let token = SessionToken::from_hex(&welcome.session)?;
        Some((ClientId::new(welcome.client_id), token, welcome.resumed))
    }
}

pub(crate) fn session_from_query(query: Option<&str>) -> Option<SessionToken> {
    let query = query?;
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        let key = parts.next()?;
        let value = parts.next().unwrap_or("");
        if key == "session" {
            return SessionToken::from_hex(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_reads_session_token() {
        let token = SessionToken::generate();
        let query = format!("foo=1&session={}", token.to_hex());
        let parsed = session_from_query(Some(&query)).unwrap();
        assert!(token.ct_eq(&parsed));
    }
}
