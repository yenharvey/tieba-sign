use chrono::{DateTime, Utc};

use crate::util::md5::md5_hex;

#[derive(Debug, Clone)]
pub struct AccountRecord {
    pub id: String,
    pub name: String,
    pub cookie: String,
    pub cookie_hash: Option<String>,
    pub enabled: bool,
    pub last_status: Option<String>,
    pub user_name: Option<String>,
    pub display_name: Option<String>,
    pub user_id: Option<i64>,
    pub tieba_uid: Option<i64>,
    pub portrait: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct AccountProfile {
    pub user_name: Option<String>,
    pub display_name: Option<String>,
    pub user_id: Option<i64>,
    pub tieba_uid: Option<i64>,
    pub portrait: Option<String>,
}

pub fn hash_cookie(cookie: &str) -> String {
    let mut pairs = cookie
        .split(';')
        .filter_map(|part| {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                return None;
            }
            let (name, value) = trimmed.split_once('=').unwrap_or((trimmed, ""));
            Some((name.trim().to_string(), value.trim().to_string()))
        })
        .collect::<Vec<_>>();

    pairs.sort_by(|left, right| left.0.cmp(&right.0));

    let normalized = pairs
        .into_iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(";");

    md5_hex(normalized.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_cookie_is_order_independent() {
        let a = hash_cookie("BDUSS=abc; STOKEN=xyz");
        let b = hash_cookie("STOKEN=xyz;BDUSS=abc");
        assert_eq!(a, b);
    }

    #[test]
    fn hash_cookie_ignores_blank_segments() {
        let a = hash_cookie("BDUSS=abc;;STOKEN=xyz");
        let b = hash_cookie("BDUSS=abc; STOKEN=xyz");
        assert_eq!(a, b);
    }
}
