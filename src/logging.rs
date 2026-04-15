use anyhow::{Context, Result};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::filter::EnvFilter;
use tracing_subscriber::fmt::time::OffsetTime;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

use crate::config::LoggingConfig;

pub fn init_logging(config: &LoggingConfig) -> Result<Vec<WorkerGuard>> {
    std::fs::create_dir_all(&config.dir)
        .with_context(|| format!("failed to create log directory `{}`", config.dir.display()))?;

    let file_appender = tracing_appender::rolling::daily(&config.dir, "tieba-sign.log");
    let (file_writer, file_guard) = tracing_appender::non_blocking(file_appender);
    let (stdout_writer, stdout_guard) = tracing_appender::non_blocking(std::io::stdout());

    let timer = local_timer();

    let console_layer = fmt::layer()
        .with_writer(stdout_writer)
        .with_target(false)
        .with_ansi(true)
        .compact()
        .with_timer(timer.clone())
        .with_filter(level_filter(&config.console_level));

    let file_layer = fmt::layer()
        .json()
        .with_writer(file_writer)
        .with_ansi(false)
        .with_current_span(false)
        .with_span_list(false)
        .with_timer(timer)
        .with_filter(level_filter(&config.file_level));

    tracing_subscriber::registry()
        .with(console_layer)
        .with(file_layer)
        .init();

    Ok(vec![stdout_guard, file_guard])
}

fn level_filter(level: &str) -> EnvFilter {
    EnvFilter::try_new(level).unwrap_or_else(|_| EnvFilter::new("info"))
}

fn local_timer() -> impl tracing_subscriber::fmt::time::FormatTime + Clone {
    let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let format = time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");

    OffsetTime::new(offset, format)
}
