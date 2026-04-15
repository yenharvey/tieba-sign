use anyhow::Result;
use chrono::Utc;

use crate::domain::sign::SignStatus;

use super::Database;

impl Database {
    pub async fn create_sign_job(
        &self,
        account_id: &str,
        trigger: &str,
        status: SignStatus,
        message: &str,
    ) -> Result<String> {
        let job_id = uuid::Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO sign_jobs (id, account_id, trigger, status, message, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
        )
        .bind(&job_id)
        .bind(account_id)
        .bind(trigger)
        .bind(status.as_str())
        .bind(message)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(job_id)
    }

    pub async fn finish_sign_job(
        &self,
        job_id: &str,
        status: SignStatus,
        message: &str,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            UPDATE sign_jobs
            SET status = ?2, message = ?3, finished_at = ?4
            WHERE id = ?1
            "#,
        )
        .bind(job_id)
        .bind(status.as_str())
        .bind(message)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn add_sign_record(
        &self,
        job_id: &str,
        forum_name: Option<&str>,
        success: bool,
        error_code: Option<&str>,
        message: &str,
        raw_response: Option<&str>,
    ) -> Result<()> {
        let record_id = uuid::Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO sign_records (
                id,
                job_id,
                forum_name,
                success,
                error_code,
                message,
                raw_response,
                created_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
        )
        .bind(record_id)
        .bind(job_id)
        .bind(forum_name)
        .bind(success)
        .bind(error_code)
        .bind(message)
        .bind(raw_response)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}
