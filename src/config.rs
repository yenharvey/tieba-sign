use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::domain::sign::DelayPolicy;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub app: AppSection,
    pub database: DatabaseConfig,
    pub logging: LoggingConfig,
    pub scheduler: SchedulerConfig,
    pub http: HttpConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppSection {
    pub data_dir: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    pub path: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingConfig {
    pub dir: PathBuf,
    pub console_level: String,
    pub file_level: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SchedulerConfig {
    pub daily_at: String,
    pub base_delay_seconds: u64,
    pub jitter_seconds: u64,
}

impl SchedulerConfig {
    pub fn delay_policy(&self) -> DelayPolicy {
        DelayPolicy {
            base_seconds: self.base_delay_seconds,
            jitter_seconds: self.jitter_seconds,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct HttpConfig {
    pub user_agent: String,
    pub timeout_seconds: u64,
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let _ = dotenvy::dotenv();

        let builder = config::Config::builder()
            .set_default("app.data_dir", "./data")?
            .set_default("database.path", "./data/tieba-sign.db")?
            .set_default("logging.dir", "./logs")?
            .set_default("logging.console_level", "info")?
            .set_default("logging.file_level", "info")?
            .set_default("scheduler.daily_at", "09:00")?
            .set_default("scheduler.base_delay_seconds", 3)?
            .set_default("scheduler.jitter_seconds", 5)?
            .set_default(
                "http.user_agent",
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36",
            )?
            .set_default("http.timeout_seconds", 20)?
            .add_source(config::File::with_name("config/default").required(false))
            .add_source(config::File::with_name("config/local").required(false))
            .add_source(config::Environment::with_prefix("TIEBA_SIGN").separator("__"));

        builder
            .build()
            .context("failed to build configuration")?
            .try_deserialize()
            .context("failed to deserialize configuration")
    }
}
