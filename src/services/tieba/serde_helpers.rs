use serde::{Deserialize, Deserializer};

pub(super) fn deserialize_boolish<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Bool(flag) => flag,
        serde_json::Value::Number(number) => number.as_i64().unwrap_or_default() != 0,
        serde_json::Value::String(text) => matches!(text.as_str(), "1" | "true" | "True"),
        _ => false,
    })
}

pub(super) fn deserialize_u32ish<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Number(number) => number.as_u64().unwrap_or_default() as u32,
        serde_json::Value::String(text) => text.parse().unwrap_or_default(),
        serde_json::Value::Bool(flag) => u32::from(flag),
        _ => 0,
    })
}

pub(super) fn parse_i64_value(value: &serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(number) => number.as_i64(),
        serde_json::Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

pub(super) fn value_to_u64(value: &serde_json::Value) -> Option<u64> {
    match value {
        serde_json::Value::Number(number) => number.as_u64(),
        serde_json::Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

pub(super) fn value_to_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        serde_json::Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

pub(super) fn extract_user_id_from_portrait(portrait: &str) -> Option<i64> {
    portrait
        .rsplit_once('?')
        .map(|(prefix, _)| prefix)
        .unwrap_or(portrait)
        .rsplit('_')
        .next()
        .and_then(|value| value.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_user_id_strips_query_and_prefix() {
        assert_eq!(
            extract_user_id_from_portrait("tb.1.abc_123456"),
            Some(123456)
        );
        assert_eq!(
            extract_user_id_from_portrait("tb.1.abc_123456?t=999"),
            Some(123456),
        );
    }
}
