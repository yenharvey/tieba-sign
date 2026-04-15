use serde::{Deserialize, Serialize};

use super::serde_helpers::{deserialize_boolish, deserialize_u32ish};

#[derive(Debug, Clone, Serialize)]
pub struct CookieValidation {
    pub valid: bool,
    pub http_status: u16,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct AccountProfile {
    pub user_name: Option<String>,
    pub display_name: Option<String>,
    pub user_id: Option<i64>,
    pub tieba_uid: Option<i64>,
    pub portrait: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FollowedForum {
    pub forum_id: u64,
    pub forum_name: String,
    #[serde(default)]
    pub user_level: u32,
    #[serde(default)]
    pub cont_sign_num: u32,
    #[serde(default)]
    pub is_sign_in: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SingleForumSignResponse {
    pub error_code: Option<String>,
    pub error_msg: Option<String>,
    pub time: Option<i64>,
    pub logid: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ForumGuideResponse {
    #[serde(default, rename = "like_forum")]
    pub forums: Vec<ForumGuideForum>,
    #[serde(
        default,
        rename = "like_forum_has_more",
        deserialize_with = "deserialize_boolish"
    )]
    pub has_more: bool,
    pub error_code: Option<serde_json::Value>,
    pub error_msg: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ForumGuideForum {
    pub forum_id: serde_json::Value,
    pub forum_name: serde_json::Value,
    #[serde(default, rename = "level_id")]
    pub user_level: serde_json::Value,
    #[serde(default, rename = "is_sign", deserialize_with = "deserialize_u32ish")]
    pub is_sign_in: u32,
}

#[derive(Debug, Deserialize)]
pub(super) struct TbsResponse {
    pub tbs: String,
    pub is_login: i32,
}

#[derive(Debug, Deserialize)]
pub(super) struct NewMoIndexResponse {
    pub no: Option<i32>,
    pub error: Option<String>,
    pub data: Option<NewMoIndexUser>,
}

#[derive(Debug, Deserialize)]
pub(super) struct NewMoIndexUser {
    #[serde(default, deserialize_with = "deserialize_boolish")]
    pub is_login: bool,
    pub id: Option<serde_json::Value>,
    pub uid: Option<serde_json::Value>,
    pub portrait: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "name_show")]
    pub display_name: Option<String>,
}
