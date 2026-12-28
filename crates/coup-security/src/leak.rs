use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakFinding {
    pub kind: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct LeakContext {
    pub viewer_id: String,
    pub hidden_card_ids: Vec<String>,
    pub foreign_session_tokens: Vec<String>,
}

pub fn scan_frame(raw: &str, ctx: &LeakContext) -> Result<(), LeakFinding> {
    for card_id in &ctx.hidden_card_ids {
        if !card_id.is_empty() && raw.contains(card_id) {
            return Err(LeakFinding {
                kind: "hidden_card",
                detail: card_id.clone(),
            });
        }
    }
    for token in &ctx.foreign_session_tokens {
        if !token.is_empty() && raw.contains(token) {
            return Err(LeakFinding {
                kind: "foreign_session_token",
                detail: token.clone(),
            });
        }
    }
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        scan_value(&value, ctx)?;
    }
    Ok(())
}

fn scan_value(value: &Value, ctx: &LeakContext) -> Result<(), LeakFinding> {
    match value {
        Value::Object(map) => {
            if map.contains_key("deck") {
                return Err(LeakFinding {
                    kind: "deck",
                    detail: "deck".into(),
                });
            }
            if let Some(players) = map.get("players").and_then(Value::as_array) {
                for player in players {
                    if let Some(obj) = player.as_object() {
                        let id = obj.get("id").and_then(Value::as_str).unwrap_or("");
                        if id != ctx.viewer_id
                            && (obj.contains_key("cards")
                                || obj.contains_key("hand")
                                || obj.contains_key("sessionToken"))
                        {
                            return Err(LeakFinding {
                                kind: "foreign_private_fields",
                                detail: id.to_string(),
                            });
                        }
                    }
                }
            }
            for child in map.values() {
                scan_value(child, ctx)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                scan_value(child, ctx)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> LeakContext {
        LeakContext {
            viewer_id: "p1".into(),
            hidden_card_ids: vec!["card-secret".into()],
            foreign_session_tokens: vec!["tok-other".into()],
        }
    }

    #[test]
    fn catches_hidden_card_and_foreign_token() {
        let leak = scan_frame(r#"{"you":{"cards":[{"id":"card-secret"}]}}"#, &ctx()).unwrap_err();
        assert_eq!(leak.kind, "hidden_card");
        let leak = scan_frame(r#"{"sessionToken":"tok-other"}"#, &ctx()).unwrap_err();
        assert_eq!(leak.kind, "foreign_session_token");
    }

    #[test]
    fn accepts_projected_snapshot() {
        let frame = r#"{"type":"snapshot","view":{"you":{"id":"p1","cards":[{"id":"own"}]},"players":[{"id":"p1","influence":2},{"id":"p2","influence":2}]}}"#;
        scan_frame(frame, &ctx()).unwrap();
    }
}
