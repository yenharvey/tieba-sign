use anyhow::{Context, Result};
use tokio_cron_scheduler::{Job, JobScheduler};
use tracing::{error, info};

use crate::config::SchedulerConfig;
use crate::db::Database;
use crate::domain::sign::DelayPolicy;
use crate::services::sign_service::SignService;

pub struct SchedulerService {
    scheduler: JobScheduler,
    db: Database,
    sign_service: SignService,
    delay_policy: DelayPolicy,
}

impl SchedulerService {
    pub async fn new(
        config: SchedulerConfig,
        db: Database,
        sign_service: SignService,
    ) -> Result<Self> {
        let scheduler = JobScheduler::new().await?;
        let cron = daily_to_cron(&config.daily_at)?;
        let delay_policy = config.delay_policy();
        let job_db = db.clone();
        let job_sign_service = sign_service.clone();

        let job = Job::new_async(cron.as_str(), move |_id, _lock| {
            let db = job_db.clone();
            let sign_service = job_sign_service.clone();

            Box::pin(async move {
                match db.list_enabled_accounts().await {
                    Ok(accounts) => {
                        if accounts.is_empty() {
                            info!("scheduler tick skipped: no enabled accounts");
                            return;
                        }

                        for account in accounts {
                            if let Err(err) = sign_service
                                .sign_all_forums(&account.name, "scheduler", delay_policy)
                                .await
                            {
                                error!(
                                    account = %account.name,
                                    error = ?err,
                                    "scheduled sign failed"
                                );
                            }
                        }
                    }
                    Err(err) => error!(error = ?err, "failed to load enabled accounts"),
                }
            })
        })?;

        scheduler.add(job).await?;

        Ok(Self {
            scheduler,
            db,
            sign_service,
            delay_policy,
        })
    }

    pub async fn start(&self) -> Result<()> {
        self.scheduler.start().await?;
        Ok(())
    }

    pub async fn shutdown(&mut self) -> Result<()> {
        self.scheduler.shutdown().await?;
        Ok(())
    }

    pub async fn run_all_enabled_accounts_once(&self, trigger: &str) -> Result<()> {
        let accounts = self.db.list_enabled_accounts().await?;

        if accounts.is_empty() {
            info!("no enabled accounts configured for one-shot scheduler run");
            return Ok(());
        }

        for account in accounts {
            self.sign_service
                .sign_all_forums(&account.name, trigger, self.delay_policy)
                .await?;
        }

        Ok(())
    }
}

fn daily_to_cron(daily_at: &str) -> Result<String> {
    let (hour_raw, minute_raw) = daily_at
        .split_once(':')
        .with_context(|| format!("invalid daily_at `{daily_at}`, expected HH:MM"))?;

    let hour: u32 = hour_raw
        .parse()
        .with_context(|| format!("invalid hour in `{daily_at}`"))?;
    let minute: u32 = minute_raw
        .parse()
        .with_context(|| format!("invalid minute in `{daily_at}`"))?;

    anyhow::ensure!(hour < 24, "hour must be in 0..24");
    anyhow::ensure!(minute < 60, "minute must be in 0..60");

    Ok(format!("0 {minute} {hour} * * *"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_to_cron_basic() {
        assert_eq!(daily_to_cron("09:00").unwrap(), "0 0 9 * * *");
        assert_eq!(daily_to_cron("23:59").unwrap(), "0 59 23 * * *");
    }

    #[test]
    fn daily_to_cron_rejects_bad_input() {
        assert!(daily_to_cron("24:00").is_err());
        assert!(daily_to_cron("09:60").is_err());
        assert!(daily_to_cron("nope").is_err());
        assert!(daily_to_cron("9:00:00").is_err());
    }
}
