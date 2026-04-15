use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::Row;

use crate::domain::account::{AccountProfile, AccountRecord, hash_cookie};

use super::Database;

const ACCOUNT_COLUMNS: &str = "id, name, cookie, cookie_hash, enabled, last_status, \
    user_name, display_name, user_id, tieba_uid, portrait, updated_at";

impl Database {
    pub async fn upsert_account(&self, name: &str, cookie: &str, enabled: bool) -> Result<()> {
        let id = uuid::Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let cookie_hash = hash_cookie(cookie);

        if let Some(existing) = self.find_account_by_cookie_hash(&cookie_hash).await? {
            anyhow::ensure!(
                existing.name == name,
                "cookie already exists as account `{}`; use that account or update it explicitly",
                existing.name
            );
        }

        sqlx::query(
            r#"
            INSERT INTO accounts (id, name, cookie, cookie_hash, enabled, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
            ON CONFLICT(name) DO UPDATE SET
                cookie = excluded.cookie,
                cookie_hash = excluded.cookie_hash,
                enabled = excluded.enabled,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(cookie)
        .bind(cookie_hash)
        .bind(enabled)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn list_accounts(&self) -> Result<Vec<AccountRecord>> {
        let sql = format!("SELECT {ACCOUNT_COLUMNS} FROM accounts ORDER BY name");
        let rows = sqlx::query(&sql).fetch_all(&self.pool).await?;
        rows.into_iter().map(map_account_row).collect()
    }

    pub async fn get_account(&self, name: &str) -> Result<Option<AccountRecord>> {
        let sql = format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE name = ?1");
        let row = sqlx::query(&sql)
            .bind(name)
            .fetch_optional(&self.pool)
            .await?;
        row.map(map_account_row).transpose()
    }

    pub async fn list_enabled_accounts(&self) -> Result<Vec<AccountRecord>> {
        let sql = format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE enabled = 1 ORDER BY name");
        let rows = sqlx::query(&sql).fetch_all(&self.pool).await?;
        rows.into_iter().map(map_account_row).collect()
    }

    pub async fn update_account_profile(
        &self,
        account_id: &str,
        profile: &AccountProfile,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            UPDATE accounts
            SET user_name = ?2,
                display_name = ?3,
                user_id = ?4,
                tieba_uid = ?5,
                portrait = ?6,
                updated_at = ?7
            WHERE id = ?1
            "#,
        )
        .bind(account_id)
        .bind(profile.user_name.as_deref())
        .bind(profile.display_name.as_deref())
        .bind(profile.user_id)
        .bind(profile.tieba_uid)
        .bind(profile.portrait.as_deref())
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn set_account_status(&self, account_id: &str, status: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            UPDATE accounts
            SET last_status = ?2, updated_at = ?3
            WHERE id = ?1
            "#,
        )
        .bind(account_id)
        .bind(status)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn find_account_by_cookie_hash(
        &self,
        cookie_hash: &str,
    ) -> Result<Option<AccountRecord>> {
        let sql = format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE cookie_hash = ?1");
        let row = sqlx::query(&sql)
            .bind(cookie_hash)
            .fetch_optional(&self.pool)
            .await?;
        row.map(map_account_row).transpose()
    }
}

fn map_account_row(row: sqlx::sqlite::SqliteRow) -> Result<AccountRecord> {
    let updated_at_raw: String = row.try_get("updated_at")?;
    let updated_at = DateTime::parse_from_rfc3339(&updated_at_raw)
        .with_context(|| format!("invalid timestamp `{updated_at_raw}`"))?
        .with_timezone(&Utc);

    Ok(AccountRecord {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        cookie: row.try_get("cookie")?,
        cookie_hash: row.try_get("cookie_hash")?,
        enabled: row.try_get("enabled")?,
        last_status: row.try_get("last_status")?,
        user_name: row.try_get("user_name")?,
        display_name: row.try_get("display_name")?,
        user_id: row.try_get("user_id")?,
        tieba_uid: row.try_get("tieba_uid")?,
        portrait: row.try_get("portrait")?,
        updated_at,
    })
}
