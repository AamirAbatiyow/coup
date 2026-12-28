use crate::error::SecurityError;

pub fn normalize_origin(origin: &str) -> String {
    origin.trim().trim_end_matches('/').to_ascii_lowercase()
}

pub fn check_origin(
    origin: Option<&str>,
    allowed: &[String],
    require_origin: bool,
) -> Result<(), SecurityError> {
    match origin {
        None | Some("") => {
            if require_origin {
                Err(SecurityError::OriginRejected)
            } else {
                Ok(())
            }
        }
        Some(value) => {
            let got = normalize_origin(value);
            let allowed = allowed.iter().any(|item| origin_matches(&got, item));
            if allowed {
                Ok(())
            } else {
                Err(SecurityError::OriginRejected)
            }
        }
    }
}

fn origin_matches(got: &str, allowed: &str) -> bool {
    let allowed = normalize_origin(allowed);
    if got == allowed {
        return true;
    }
    got.strip_prefix(&allowed)
        .is_some_and(|rest| rest.starts_with(':') && rest[1..].bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_allowlisted_origin_with_port() {
        let allowed = vec!["http://127.0.0.1".into()];
        check_origin(Some("http://127.0.0.1:3456"), &allowed, true).unwrap();
    }

    #[test]
    fn rejects_foreign_and_missing_origin() {
        let allowed = vec!["http://127.0.0.1".into()];
        assert_eq!(
            check_origin(Some("https://evil.example"), &allowed, true),
            Err(SecurityError::OriginRejected)
        );
        assert_eq!(
            check_origin(None, &allowed, true),
            Err(SecurityError::OriginRejected)
        );
    }
}
