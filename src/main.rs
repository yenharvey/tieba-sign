mod app;
mod cli;
mod config;
mod db;
mod domain;
mod logging;
mod services;
mod util;

use anyhow::Result;
use clap::Parser;

use crate::app::App;
use crate::cli::Cli;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = config::AppConfig::load()?;
    let _guards = logging::init_logging(&config.logging)?;
    let app = App::bootstrap(config).await?;

    app.run(cli).await
}
