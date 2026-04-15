use anyhow::{Context, Result};
use tokio::time::{Duration, sleep};
use tracing::{error, info};

use crate::db::Database;
use crate::domain::account::{AccountProfile as StoredAccountProfile, AccountRecord};
use crate::domain::sign::{
    DelayPolicy, SignAllResult, SignForumResult, SignOptions, SignRunResult, SignStatus,
};
use crate::services::tieba::TiebaClient;
use crate::services::tieba::classifier::{SignOutcome, classify_sign_response};
use crate::services::tieba::dto::{AccountProfile, CookieValidation, FollowedForum};
use crate::services::tieba::sign::SingleForumSignRequest;

const STATUS_COOKIE_INVALID: &str = "cookie-invalid";
const ERROR_CODE_COOKIE_INVALID: &str = "cookie_invalid";
const ERROR_CODE_REQUEST_FAILED: &str = "request_failed";

#[derive(Clone)]
pub struct SignService {
    db: Database,
    client: TiebaClient,
}

impl SignService {
    pub fn new(db: Database, client: TiebaClient) -> Self {
        Self { db, client }
    }

    pub async fn validate_cookie(&self, account: &AccountRecord) -> Result<CookieValidation> {
        self.client.validate_cookie(&account.cookie).await
    }

    pub async fn list_followed_forums(&self, account_name: &str) -> Result<Vec<FollowedForum>> {
        let account = self.lookup_account(account_name).await?;
        let validation = self.client.validate_cookie(&account.cookie).await?;
        anyhow::ensure!(validation.valid, "cookie invalid: {}", validation.message);
        self.client.fetch_followed_forums(&account.cookie).await
    }

    pub async fn sync_account_profile(&self, account_name: &str) -> Result<AccountProfile> {
        let account = self.lookup_account(account_name).await?;
        let profile = self.client.fetch_account_profile(&account.cookie).await?;
        self.db
            .update_account_profile(
                &account.id,
                &StoredAccountProfile {
                    user_name: profile.user_name.clone(),
                    display_name: profile.display_name.clone(),
                    user_id: profile.user_id,
                    tieba_uid: profile.tieba_uid,
                    portrait: profile.portrait.clone(),
                },
            )
            .await?;
        Ok(profile)
    }

    pub async fn sign_one_forum(&self, options: SignOptions) -> Result<SignRunResult> {
        let account = self.lookup_account(&options.account_name).await?;
        let job_id = self
            .db
            .create_sign_job(
                &account.id,
                &options.trigger,
                SignStatus::Running,
                "job started",
            )
            .await?;

        let validation = self.client.validate_cookie(&account.cookie).await?;
        if !validation.valid {
            let message = format!("cookie invalid: {}", validation.message);
            self.record_cookie_invalid(&account, &job_id, options.forum_name.as_deref(), &message)
                .await?;
            return Ok(SignRunResult {
                job_id,
                account_name: account.name,
                status: SignStatus::Failed.as_str().to_string(),
                message,
            });
        }

        let forum = resolve_target_forum(&self.client, &account.cookie, &options).await?;
        let result = self
            .execute_single_forum_sign(
                &account,
                &job_id,
                &forum.forum_name,
                &forum.forum_id.to_string(),
            )
            .await?;

        Ok(SignRunResult {
            job_id: result.job_id,
            account_name: result.account_name,
            status: result.status,
            message: result.message,
        })
    }

    pub async fn sign_all_forums(
        &self,
        account_name: &str,
        trigger: &str,
        delay_policy: DelayPolicy,
    ) -> Result<SignAllResult> {
        let account = self.lookup_account(account_name).await?;
        let job_id = self
            .db
            .create_sign_job(
                &account.id,
                trigger,
                SignStatus::Running,
                "bulk sign job started",
            )
            .await?;

        let validation = self.client.validate_cookie(&account.cookie).await?;
        if !validation.valid {
            let message = format!("cookie invalid: {}", validation.message);
            self.record_cookie_invalid(&account, &job_id, None, &message)
                .await?;
            return Ok(SignAllResult {
                job_id,
                account_name: account.name,
                total: 0,
                success: 0,
                failed: 1,
                skipped: 0,
                status: SignStatus::Failed.as_str().to_string(),
                message,
            });
        }

        let forums = self.client.fetch_followed_forums(&account.cookie).await?;
        let unsigned_forums = forums
            .into_iter()
            .filter(|forum| forum.is_sign_in == 0)
            .collect::<Vec<_>>();

        if unsigned_forums.is_empty() {
            let message = "no unsigned followed forums found".to_string();
            self.db
                .finish_sign_job(&job_id, SignStatus::Success, &message)
                .await?;
            self.db
                .set_account_status(&account.id, SignStatus::Success.as_str())
                .await?;

            return Ok(SignAllResult {
                job_id,
                account_name: account.name,
                total: 0,
                success: 0,
                failed: 0,
                skipped: 0,
                status: SignStatus::Success.as_str().to_string(),
                message,
            });
        }

        let tbs = self.client.fetch_tbs(&account.cookie).await?;
        let total = unsigned_forums.len();
        let mut success = 0;
        let mut failed = 0;

        for (index, forum) in unsigned_forums.iter().enumerate() {
            let delay_seconds = delay_policy.sample();
            if index > 0 && delay_seconds > 0 {
                info!(
                    account = %account.name,
                    forum = %forum.forum_name,
                    delay_seconds,
                    "waiting before next forum sign"
                );
                sleep(Duration::from_secs(delay_seconds)).await;
            }

            let outcome = self
                .execute_single_forum_sign_with_tbs(
                    &account,
                    &job_id,
                    &forum.forum_name,
                    &forum.forum_id.to_string(),
                    &tbs,
                )
                .await;

            match outcome {
                Ok(result) if result.status == SignStatus::Success.as_str() => success += 1,
                Ok(_) => failed += 1,
                Err(err) => {
                    failed += 1;
                    let message = format!("forum sign request failed: {err:#}");
                    error!(
                        account = %account.name,
                        forum = %forum.forum_name,
                        error = ?err,
                        "bulk forum sign failed"
                    );
                    self.db
                        .add_sign_record(
                            &job_id,
                            Some(&forum.forum_name),
                            false,
                            Some(ERROR_CODE_REQUEST_FAILED),
                            &message,
                            None,
                        )
                        .await?;
                }
            }
        }

        let status = if failed == 0 {
            SignStatus::Success
        } else {
            SignStatus::Failed
        };
        let message =
            format!("bulk sign finished: total={total}, success={success}, failed={failed}");
        self.db.finish_sign_job(&job_id, status, &message).await?;
        self.db
            .set_account_status(&account.id, status.as_str())
            .await?;

        Ok(SignAllResult {
            job_id,
            account_name: account.name,
            total,
            success,
            failed,
            skipped: 0,
            status: status.as_str().to_string(),
            message,
        })
    }

    async fn lookup_account(&self, account_name: &str) -> Result<AccountRecord> {
        self.db
            .get_account(account_name)
            .await?
            .with_context(|| format!("account `{account_name}` not found"))
    }

    async fn record_cookie_invalid(
        &self,
        account: &AccountRecord,
        job_id: &str,
        forum_name: Option<&str>,
        message: &str,
    ) -> Result<()> {
        self.db
            .finish_sign_job(job_id, SignStatus::Failed, message)
            .await?;
        self.db
            .set_account_status(&account.id, STATUS_COOKIE_INVALID)
            .await?;
        self.db
            .add_sign_record(
                job_id,
                forum_name,
                false,
                Some(ERROR_CODE_COOKIE_INVALID),
                message,
                None,
            )
            .await?;
        Ok(())
    }

    async fn execute_single_forum_sign(
        &self,
        account: &AccountRecord,
        job_id: &str,
        forum_name: &str,
        forum_id: &str,
    ) -> Result<SignForumResult> {
        let tbs = self.client.fetch_tbs(&account.cookie).await?;
        self.execute_single_forum_sign_with_tbs(account, job_id, forum_name, forum_id, &tbs)
            .await
    }

    async fn execute_single_forum_sign_with_tbs(
        &self,
        account: &AccountRecord,
        job_id: &str,
        forum_name: &str,
        forum_id: &str,
        tbs: &str,
    ) -> Result<SignForumResult> {
        let request = SingleForumSignRequest::new(forum_name, forum_id, tbs);
        let response = self.client.sign_forum(&account.cookie, &request).await?;
        let SignOutcome {
            status,
            message,
            error_code,
        } = classify_sign_response(&response);
        let raw_response = serde_json::to_string(&response)?;

        self.db.finish_sign_job(job_id, status, &message).await?;
        self.db
            .set_account_status(&account.id, status.as_str())
            .await?;
        self.db
            .add_sign_record(
                job_id,
                Some(forum_name),
                matches!(status, SignStatus::Success),
                error_code.as_deref(),
                &message,
                Some(&raw_response),
            )
            .await?;

        info!(
            account = %account.name,
            forum = %forum_name,
            status = status.as_str(),
            job_id = %job_id,
            "single forum sign finished"
        );

        Ok(SignForumResult {
            job_id: job_id.to_string(),
            account_name: account.name.clone(),
            forum_name: forum_name.to_string(),
            status: status.as_str().to_string(),
            error_code,
            message,
        })
    }
}

async fn resolve_target_forum(
    client: &TiebaClient,
    cookie: &str,
    options: &SignOptions,
) -> Result<FollowedForum> {
    if let (Some(forum_id), Some(forum_name)) = (options.forum_id, options.forum_name.clone()) {
        return Ok(FollowedForum {
            forum_id,
            forum_name,
            user_level: 0,
            cont_sign_num: 0,
            is_sign_in: 0,
        });
    }

    client
        .fetch_followed_forums(cookie)
        .await?
        .into_iter()
        .find(|forum| forum.is_sign_in == 0)
        .context("no unsigned followed forum found")
}
