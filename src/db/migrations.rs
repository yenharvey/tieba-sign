use anyhow::Result;
use sqlx::{Pool, Row, Sqlite};

use crate::domain::account::hash_cookie;

pub(super) async fn run(pool: &Pool<Sqlite>) -> Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            cookie TEXT NOT NULL,
            cookie_hash TEXT UNIQUE,
            enabled INTEGER NOT NULL DEFAULT 1,
            last_status TEXT,
            user_name TEXT,
            display_name TEXT,
            user_id INTEGER,
            tieba_uid INTEGER,
            portrait TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await?;

    ensure_account_column(pool, "cookie_hash", "TEXT").await?;
    ensure_account_column(pool, "user_name", "TEXT").await?;
    ensure_account_column(pool, "display_name", "TEXT").await?;
    ensure_account_column(pool, "user_id", "INTEGER").await?;
    ensure_account_column(pool, "tieba_uid", "INTEGER").await?;
    ensure_account_column(pool, "portrait", "TEXT").await?;
    backfill_cookie_hashes(pool).await?;
    ensure_account_unique_index(pool, "idx_accounts_cookie_hash", "cookie_hash").await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS sign_jobs (
            id TEXT PRIMARY KEY,
            account_id TEXT NOT NULL,
            trigger TEXT NOT NULL,
            status TEXT NOT NULL,
            message TEXT NOT NULL,
            created_at TEXT NOT NULL,
            finished_at TEXT,
            FOREIGN KEY (account_id) REFERENCES accounts(id)
        )
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS sign_records (
            id TEXT PRIMARY KEY,
            job_id TEXT NOT NULL,
            forum_name TEXT,
            success INTEGER NOT NULL,
            error_code TEXT,
            message TEXT NOT NULL,
            raw_response TEXT,
            created_at TEXT NOT NULL,
            FOREIGN KEY (job_id) REFERENCES sign_jobs(id)
        )
        "#,
    )
    .execute(pool)
    .await?;

    Ok(())
}

async fn ensure_account_column(pool: &Pool<Sqlite>, column: &str, definition: &str) -> Result<()> {
    let existing_columns = sqlx::query("PRAGMA table_info(accounts)")
        .fetch_all(pool)
        .await?;

    let already_exists = existing_columns.iter().any(|row| {
        row.try_get::<String, _>("name")
            .map(|name| name == column)
            .unwrap_or(false)
    });

    if already_exists {
        return Ok(());
    }

    let statement = format!("ALTER TABLE accounts ADD COLUMN {column} {definition}");
    sqlx::query(&statement).execute(pool).await?;
    Ok(())
}

async fn ensure_account_unique_index(
    pool: &Pool<Sqlite>,
    index_name: &str,
    column: &str,
) -> Result<()> {
    let statement = format!(
        "CREATE UNIQUE INDEX IF NOT EXISTS {index_name} ON accounts({column}) WHERE {column} IS NOT NULL"
    );
    sqlx::query(&statement).execute(pool).await?;
    Ok(())
}

async fn backfill_cookie_hashes(pool: &Pool<Sqlite>) -> Result<()> {
    let rows = sqlx::query("SELECT id, cookie FROM accounts WHERE cookie_hash IS NULL")
        .fetch_all(pool)
        .await?;

    for row in rows {
        let id: String = row.try_get("id")?;
        let cookie: String = row.try_get("cookie")?;
        let cookie_hash = hash_cookie(&cookie);
        sqlx::query("UPDATE accounts SET cookie_hash = ?2 WHERE id = ?1")
            .bind(id)
            .bind(cookie_hash)
            .execute(pool)
            .await?;
    }

    Ok(())
}
