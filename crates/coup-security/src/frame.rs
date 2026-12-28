use serde_json::Value;

use crate::error::SecurityError;

pub fn check_frame_size(bytes: &[u8], max: usize) -> Result<(), SecurityError> {
    if bytes.len() > max {
        Err(SecurityError::FrameTooLarge { max })
    } else {
        Ok(())
    }
}

pub fn parse_json_limited(text: &str, max_depth: usize) -> Result<Value, SecurityError> {
    let value: Value = serde_json::from_str(text).map_err(|_| SecurityError::Malformed)?;
    if json_depth(&value) > max_depth {
        return Err(SecurityError::JsonTooDeep { max: max_depth });
    }
    if !value.is_object() {
        return Err(SecurityError::Malformed);
    }
    Ok(value)
}

pub fn json_depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(json_depth).max().unwrap_or(0),
        Value::Object(map) => 1 + map.values().map(json_depth).max().unwrap_or(0),
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_oversize_and_deep_json() {
        check_frame_size(&[0; 9], 8).unwrap_err();
        let deep = format!("{}1{}", "{\"a\":".repeat(9), "}".repeat(9));
        assert!(matches!(
            parse_json_limited(&deep, 8),
            Err(SecurityError::JsonTooDeep { .. })
        ));
        parse_json_limited("{\"type\":\"start\"}", 8).unwrap();
        assert_eq!(parse_json_limited("[]", 8), Err(SecurityError::Malformed));
        assert_eq!(parse_json_limited("{", 8), Err(SecurityError::Malformed));
    }
}
