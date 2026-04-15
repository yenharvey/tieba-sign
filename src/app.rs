use anyhow::{Context, Result};
use tracing::{error, info, warn};

use crate::cli::output;
use crate::cli::{AccountCommands, Cli, Commands};
use crate::config::AppConfig;
use crate::db::Database;
use crate::domain::sign::SignOptions;
use crate::services::scheduler::SchedulerService;
use crate::services::sign_service::SignService;
use crate::services::tieba::TiebaClient;

pub struct App {
    config: AppConfig,
    db: Database,
    sign_service: SignService,
}

impl App {
    pub async fn bootstrap(config: AppConfig) -> Result<Self> {
        tokio::fs::create_dir_all(&config.app.data_dir)
            .await
            .with_context(|| {
                format!(
                    "failed to create data directory `{}`",
                    config.app.data_dir.display()
                )
            })?;

        let db = Database::connect(&config.database).await?;
        db.migrate().await?;

        let client = TiebaClient::new(&config.http)?;
        let sign_service = SignService::new(db.clone(), client);

        Ok(Self {
            config,
            db,
            sign_service,
        })
    }

    pub async fn run(self, cli: Cli) -> Result<()> {
        match cli.command {
            Commands::Account { command } => self.run_account_command(command).await,
            Commands::CheckCookie { account } => self.check_cookie(&account).await,
            Commands::Forums { account } => self.forums(&account).await,
            Commands::Sign {
                account,
                forum,
                default_first,
            } => self.sign(&account, forum.as_deref(), default_first).await,
            Commands::SignAll {
                account,
                delay_seconds,
                jitter_seconds,
            } => self.sign_all(&account, delay_seconds, jitter_seconds).await,
            Commands::Daemon { run_on_start } => self.daemon(run_on_start).await,
        }
    }

    async fn run_account_command(&self, command: AccountCommands) -> Result<()> {
        match command {
            AccountCommands::Add {
                name,
                cookie,
                enabled,
            } => {
                self.db
                    .upsert_account(&name, &cookie, enabled)
                    .await
                    .with_context(|| format!("failed to save account `{name}`"))?;

                match self.sign_service.sync_account_profile(&name).await {
                    Ok(profile) => info!(
                        account = %name,
                        user_name = profile.user_name.as_deref().unwrap_or(""),
                        user_id = profile.user_id.unwrap_or_default(),
                        "account profile synced"
                    ),
                    Err(err) => warn!(
                        account = %name,
                        error = ?err,
                        "account saved but profile sync failed"
                    ),
                }

                info!(account = %name, enabled, "account saved");
                Ok(())
            }
            AccountCommands::List => {
                let accounts = self.db.list_accounts().await?;
                output::print_accounts(&accounts);
                Ok(())
            }
        }
    }

    async fn check_cookie(&self, account: &str) -> Result<()> {
        let account_record = self
            .db
            .get_account(account)
            .await?
            .with_context(|| format!("account `{account}` not found"))?;

        let validation = self
            .sign_service
            .validate_cookie(&account_record)
            .await
            .with_context(|| format!("failed to validate cookie for `{account}`"))?;

        if validation.valid {
            match self.sign_service.sync_account_profile(account).await {
                Ok(profile) => info!(
                    account = %account_record.name,
                    user_name = profile.user_name.as_deref().unwrap_or(""),
                    user_id = profile.user_id.unwrap_or_default(),
                    "account profile synced during cookie check"
                ),
                Err(err) => warn!(
                    account = %account_record.name,
                    error = ?err,
                    "cookie check passed but account profile sync failed"
                ),
            }
            info!(
                account = %account_record.name,
                http_status = validation.http_status,
                message = %validation.message,
                "cookie validation succeeded"
            );
        } else {
            error!(
                account = %account_record.name,
                http_status = validation.http_status,
                message = %validation.message,
                "cookie validation failed"
            );
        }

        Ok(())
    }

    async fn forums(&self, account: &str) -> Result<()> {
        let forums = self.sign_service.list_followed_forums(account).await?;
        output::print_forums(&forums);
        Ok(())
    }

    async fn sign(
        &self,
        account: &str,
        forum_name: Option<&str>,
        default_first: bool,
    ) -> Result<()> {
        let forums = self.sign_service.list_followed_forums(account).await?;

        if forums.is_empty() {
            warn!(account, "no followed forums found");
            return Ok(());
        }

        let selected = if let Some(target_name) = forum_name {
            forums
                .iter()
                .find(|forum| forum.forum_name == target_name)
                .cloned()
                .with_context(|| format!("followed forum `{target_name}` not found"))?
        } else if default_first {
            forums
                .iter()
                .find(|forum| forum.is_sign_in == 0)
                .or_else(|| forums.first())
                .cloned()
                .context("no forum available to sign")?
        } else {
            output::select_forum_interactively(&forums)?
        };

        let result = self
            .sign_service
            .sign_one_forum(SignOptions {
                account_name: account.to_string(),
                forum_id: Some(selected.forum_id),
                forum_name: Some(selected.forum_name.clone()),
                trigger: "manual".to_string(),
            })
            .await?;

        output::report_single_sign(&result);
        Ok(())
    }

    async fn sign_all(
        &self,
        account: &str,
        delay_seconds: Option<u64>,
        jitter_seconds: Option<u64>,
    ) -> Result<()> {
        let mut delay_policy = self.config.scheduler.delay_policy();
        if let Some(seconds) = delay_seconds {
            delay_policy.base_seconds = seconds;
        }
        if let Some(seconds) = jitter_seconds {
            delay_policy.jitter_seconds = seconds;
        }

        let result = self
            .sign_service
            .sign_all_forums(account, "manual-bulk", delay_policy)
            .await?;

        output::report_bulk_sign(&result, delay_policy);
        Ok(())
    }

    async fn daemon(self, run_on_start: bool) -> Result<()> {
        let mut scheduler = SchedulerService::new(
            self.config.scheduler.clone(),
            self.db.clone(),
            self.sign_service.clone(),
        )
        .await?;

        if run_on_start {
            info!("running an immediate sign pass before scheduler starts");
            scheduler
                .run_all_enabled_accounts_once("daemon-start")
                .await?;
        }

        scheduler.start().await?;

        info!(
            schedule = %self.config.scheduler.daily_at,
            "scheduler is running; press Ctrl+C to stop"
        );

        tokio::signal::ctrl_c()
            .await
            .context("failed to listen for shutdown signal")?;

        warn!("shutdown signal received");
        scheduler.shutdown().await?;
        Ok(())
    }
}
