use std::borrow::Cow;

pub const TOKEN_MAX_BYTES: usize = 512;

pub const OBJECT_ID_MAX_BYTES: usize = 128;

const HINT_CHARS: usize = 4;

const MIN_SECRET: usize = 8;

const MASK: &str = "<redacted>";

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("{field} 看起来不完整，请复制完整内容后重试")]
    Empty { field: &'static str },
    #[error("{field} 太长了（上限 {limit} 个字符），请只复制 sessionToken 本身")]
    TooLong { field: &'static str, limit: usize },
    #[error("{field} 含有无法识别的字符，请重新复制后再试")]
    Illegal { field: &'static str },
}

pub fn normalize_token(raw: &str) -> Result<&str, TokenError> {
    normalize(raw, TOKEN_MAX_BYTES, true, "token")
}

pub fn normalize_object_id(raw: &str) -> Result<&str, TokenError> {
    normalize(raw, OBJECT_ID_MAX_BYTES, false, "object_id")
}

fn normalize<'a>(
    raw: &'a str,
    limit: usize,
    required: bool,
    field: &'static str,
) -> Result<&'a str, TokenError> {
    let text = raw.trim();
    if text.is_empty() {
        return if required {
            Err(TokenError::Empty { field })
        } else {
            Ok(text)
        };
    }
    if text.len() > limit {
        return Err(TokenError::TooLong { field, limit });
    }
    if !text.bytes().all(acceptable) {
        return Err(TokenError::Illegal { field });
    }
    Ok(text)
}

pub fn redacted(raw: &str) -> String {
    let count = raw.chars().count();
    if count <= HINT_CHARS {
        return String::from("*");
    }
    let tail: String = raw.chars().skip(count - HINT_CHARS).collect();
    format!("***{tail}")
}

pub fn scrub<'a>(detail: &'a str, secrets: &[&str]) -> Cow<'a, str> {
    let mut current: Cow<'a, str> = Cow::Borrowed(detail);
    for secret in secrets {
        let secret = secret.trim();
        if secret.len() < MIN_SECRET || !current.contains(secret) {
            continue;
        }
        current = Cow::Owned(current.replace(secret, MASK));
    }
    current
}

const fn acceptable(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'-' | b'_' | b'.' | b'~' | b'+' | b'/' | b'=' | b':'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "3a6f1c9e0b7d4528a1c3e5f70b9d2468";

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(normalize_token("  abcDEF123  "), Ok("abcDEF123"));
        assert_eq!(normalize_token("\t\n abc.def-_~+/=: \r\n"), Ok("abc.def-_~+/=:"));
    }

    #[test]
    fn rejects_empty_and_blank_tokens() {
        assert_eq!(normalize_token(""), Err(TokenError::Empty { field: "token" }));
        assert_eq!(
            normalize_token("   \t\r\n "),
            Err(TokenError::Empty { field: "token" })
        );
        let message = TokenError::Empty { field: "token" }.to_string();
        assert!(message.contains("token"));
        assert!(!message.contains("SQL"));
    }

    #[test]
    fn rejects_over_long_tokens() {
        let wide = "a".repeat(TOKEN_MAX_BYTES);
        assert_eq!(normalize_token(&wide), Ok(wide.as_str()));
        let over = "a".repeat(TOKEN_MAX_BYTES + 1);
        assert_eq!(
            normalize_token(&over),
            Err(TokenError::TooLong {
                field: "token",
                limit: TOKEN_MAX_BYTES
            })
        );
    }

    #[test]
    fn rejects_control_and_non_ascii_bytes() {
        assert_eq!(
            normalize_token("abc\u{0}def"),
            Err(TokenError::Illegal { field: "token" })
        );
        assert_eq!(
            normalize_token("abc\u{7f}def"),
            Err(TokenError::Illegal { field: "token" })
        );
        assert_eq!(
            normalize_token("abc def"),
            Err(TokenError::Illegal { field: "token" })
        );
        assert_eq!(
            normalize_token("eyJhbGciOi\u{4e2d}"),
            Err(TokenError::Illegal { field: "token" })
        );
    }

    #[test]
    fn accepts_realistic_tokens() {
        assert_eq!(normalize_token(SAMPLE), Ok(SAMPLE));
        assert_eq!(
            normalize_token("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig-_abc="),
            Ok("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig-_abc=")
        );
    }

    #[test]
    fn object_id_may_be_empty_but_token_may_not() {
        assert_eq!(normalize_object_id(""), Ok(""));
        assert_eq!(normalize_object_id("  "), Ok(""));
        assert_eq!(normalize_object_id(SAMPLE), Ok(SAMPLE));
        assert_eq!(
            normalize_object_id("bad id"),
            Err(TokenError::Illegal { field: "object_id" })
        );
    }

    #[test]
    fn redaction_keeps_only_the_tail() {
        assert_eq!(redacted(SAMPLE), "***2468");
        assert_eq!(redacted("abc"), "*");
        assert_eq!(redacted(""), "*");
        let hint = redacted(SAMPLE);
        assert!(!hint.contains("3a6f1c9e"));
    }

    #[test]
    fn scrub_masks_known_secrets_only() {
        let detail = format!("duplicate key value violates unique constraint \"phg_binding_token\" on {SAMPLE}");
        let masked = scrub(&detail, &[SAMPLE, ""]);
        assert!(!masked.contains(SAMPLE));
        assert!(masked.contains(MASK));
        assert!(masked.contains("phg_binding_token"));
        assert!(matches!(scrub("短坑", &[SAMPLE]), Cow::Borrowed(_)));
        assert_eq!(scrub(&detail, &[]), Cow::Borrowed(detail.as_str()));
    }
}
