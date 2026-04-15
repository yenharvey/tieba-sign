use crate::domain::sign::SignStatus;

use super::dto::SingleForumSignResponse;

pub struct SignOutcome {
    pub status: SignStatus,
    pub message: String,
    pub error_code: Option<String>,
}

pub fn classify_sign_response(response: &SingleForumSignResponse) -> SignOutcome {
    match response.error_code.as_deref() {
        Some("0") => SignOutcome {
            status: SignStatus::Success,
            message: "forum sign succeeded".to_string(),
            error_code: response.error_code.clone(),
        },
        Some("160002") => SignOutcome {
            status: SignStatus::Success,
            message: response
                .error_msg
                .clone()
                .unwrap_or_else(|| "forum already signed today".to_string()),
            error_code: response.error_code.clone(),
        },
        other => SignOutcome {
            status: SignStatus::Failed,
            message: response
                .error_msg
                .clone()
                .unwrap_or_else(|| "forum sign failed".to_string()),
            error_code: other.map(ToString::to_string),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(code: Option<&str>, msg: Option<&str>) -> SingleForumSignResponse {
        SingleForumSignResponse {
            error_code: code.map(str::to_string),
            error_msg: msg.map(str::to_string),
            time: None,
            logid: None,
        }
    }

    #[test]
    fn code_zero_is_success() {
        let outcome = classify_sign_response(&response(Some("0"), None));
        assert!(matches!(outcome.status, SignStatus::Success));
    }

    #[test]
    fn already_signed_is_success_with_server_message() {
        let outcome = classify_sign_response(&response(Some("160002"), Some("已经签到")));
        assert!(matches!(outcome.status, SignStatus::Success));
        assert_eq!(outcome.message, "已经签到");
    }

    #[test]
    fn other_codes_are_failure() {
        let outcome = classify_sign_response(&response(Some("999"), Some("oops")));
        assert!(matches!(outcome.status, SignStatus::Failed));
        assert_eq!(outcome.error_code.as_deref(), Some("999"));
    }
}
