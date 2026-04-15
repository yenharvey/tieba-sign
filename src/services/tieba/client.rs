use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::Client;
use reqwest::header::{COOKIE, HeaderMap, HeaderValue, USER_AGENT};

use crate::config::HttpConfig;

use super::dto::{
    AccountProfile, CookieValidation, FollowedForum, ForumGuideResponse, NewMoIndexResponse,
    SingleForumSignResponse, TbsResponse,
};
use super::serde_helpers::{
    extract_user_id_from_portrait, parse_i64_value, value_to_string, value_to_u64,
};
use super::sign::SingleForumSignRequest;

#[derive(Debug, Clone)]
pub struct TiebaClient {
    client: Client,
}

impl TiebaClient {
    pub fn new(config: &HttpConfig) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_str(&config.user_agent)
                .context("invalid user agent in HTTP config")?,
        );

        let client = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()
            .context("unable to construct tieba HTTP client")?;

        Ok(Self { client })
    }

    pub async fn validate_cookie(&self, cookie: &str) -> Result<CookieValidation> {
        let response = self
            .client
            .get("https://tieba.baidu.com/index.html")
            .header(COOKIE, cookie)
            .send()
            .await
            .context("failed to call tieba homepage for cookie validation")?;

        let status = response.status().as_u16();
        let body = response
            .text()
            .await
            .context("failed to read tieba validation response body")?;

        let valid = status == 200
            && !body.contains("登录")
            && !body.contains("请先登录")
            && !body.contains("err_login");

        let message = if valid {
            "cookie check passed".to_string()
        } else {
            "tieba homepage indicates login is required".to_string()
        };

        Ok(CookieValidation {
            valid,
            http_status: status,
            message,
        })
    }

    pub async fn fetch_followed_forums(&self, cookie: &str) -> Result<Vec<FollowedForum>> {
        let tbs = self.fetch_tbs(cookie).await?;
        let mut page_no = 1;
        let mut forums = Vec::new();

        loop {
            let page_no_value = page_no.to_string();
            let response = self
                .client
                .post("https://tieba.baidu.com/c/f/forum/forumGuide")
                .header(COOKIE, cookie)
                .header(
                    "Content-Type",
                    "application/x-www-form-urlencoded;charset=UTF-8",
                )
                .header("Accept", "application/json, text/plain, */*")
                .header("Subapp-Type", "hybrid")
                .form(&[
                    ("tbs", tbs.as_str()),
                    ("sort_type", "3"),
                    ("call_from", "3"),
                    ("page_no", page_no_value.as_str()),
                    ("res_num", "200"),
                ])
                .send()
                .await
                .with_context(|| format!("failed to fetch followed forums page {page_no}"))?
                .json::<ForumGuideResponse>()
                .await
                .with_context(|| format!("failed to parse followed forums page {page_no}"))?;

            let error_code = response.error_code.as_ref().and_then(value_to_string);
            if error_code.as_deref().unwrap_or("0") != "0" {
                anyhow::bail!(
                    "tieba returned an error while fetching followed forums page {}: {}",
                    page_no,
                    response
                        .error_msg
                        .as_ref()
                        .and_then(value_to_string)
                        .or(error_code)
                        .unwrap_or_else(|| "unknown".to_string())
                );
            }

            let page_forums = response.forums.into_iter().filter_map(|forum| {
                let forum_id = value_to_u64(&forum.forum_id)?;
                let forum_name = value_to_string(&forum.forum_name)?;

                Some(FollowedForum {
                    forum_id,
                    forum_name,
                    user_level: value_to_u64(&forum.user_level).unwrap_or_default() as u32,
                    cont_sign_num: 0,
                    is_sign_in: forum.is_sign_in,
                })
            });
            forums.extend(page_forums);

            if !response.has_more {
                break;
            }
            page_no += 1;
        }

        forums.sort_by(|left, right| left.forum_name.cmp(&right.forum_name));
        forums.dedup_by(|left, right| left.forum_id == right.forum_id);

        Ok(forums)
    }

    pub async fn fetch_tbs(&self, cookie: &str) -> Result<String> {
        let response = self
            .client
            .get("https://tieba.baidu.com/dc/common/tbs")
            .header(COOKIE, cookie)
            .header("Accept", "application/json, text/plain, */*")
            .header("x-requested-with", "XMLHttpRequest")
            .send()
            .await
            .context("failed to fetch tbs")?
            .json::<TbsResponse>()
            .await
            .context("failed to parse tbs response")?;

        anyhow::ensure!(
            response.is_login == 1,
            "tieba tbs endpoint reports not logged in"
        );
        Ok(response.tbs)
    }

    pub async fn fetch_account_profile(&self, cookie: &str) -> Result<AccountProfile> {
        let response = self
            .client
            .get("https://tieba.baidu.com/mo/q/newmoindex?need_user=1")
            .header(COOKIE, cookie)
            .header("Accept", "application/json, text/plain, */*")
            .header("Referer", "https://tieba.baidu.com/index.html")
            .header("x-requested-with", "XMLHttpRequest")
            .send()
            .await
            .context("failed to fetch account profile via pc index endpoint")?
            .json::<NewMoIndexResponse>()
            .await
            .context("failed to parse pc index profile response")?;

        if response.no.unwrap_or_default() != 0 {
            anyhow::bail!(
                "tieba pc index endpoint rejected the account cookie: {}",
                response
                    .error
                    .unwrap_or_else(|| "unknown error".to_string())
            );
        }

        let user = response
            .data
            .context("tieba pc index response did not contain user data")?;
        anyhow::ensure!(
            user.is_login,
            "tieba pc index endpoint reports not logged in"
        );
        let user_id = user
            .id
            .as_ref()
            .and_then(parse_i64_value)
            .or_else(|| user.uid.as_ref().and_then(parse_i64_value))
            .or_else(|| {
                user.portrait
                    .as_deref()
                    .and_then(extract_user_id_from_portrait)
            });

        Ok(AccountProfile {
            user_name: user.name,
            display_name: user.display_name,
            user_id,
            tieba_uid: user.uid.as_ref().and_then(parse_i64_value),
            portrait: user.portrait,
        })
    }

    pub async fn sign_forum(
        &self,
        cookie: &str,
        request: &SingleForumSignRequest,
    ) -> Result<SingleForumSignResponse> {
        let referer = format!(
            "https://tieba.baidu.com/f?kw={}&fr=personpage",
            urlencoding::encode(&request.kw)
        );
        let client_type = request.client_type.to_string();

        self.client
            .post("https://tieba.baidu.com/c/c/forum/sign_pc")
            .header(COOKIE, cookie)
            .header("Accept", "application/json, text/plain, */*")
            .header(
                "Content-Type",
                "application/x-www-form-urlencoded;charset=UTF-8",
            )
            .header("Origin", "https://tieba.baidu.com")
            .header("Referer", referer)
            .header("x-requested-with", "XMLHttpRequest")
            .form(&[
                ("kw", request.kw.as_str()),
                ("fid", request.fid.as_str()),
                ("sign_from", request.sign_from.as_str()),
                ("sample_id", request.sample_id.as_str()),
                ("tbs", request.tbs.as_str()),
                ("subapp_type", request.subapp_type.as_str()),
                ("_client_type", client_type.as_str()),
                ("sign", request.sign.as_str()),
            ])
            .send()
            .await
            .context("failed to call tieba single-forum sign endpoint")?
            .json::<SingleForumSignResponse>()
            .await
            .context("failed to parse tieba single-forum sign response")
    }
}
