pub mod output;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "tieba-sign",
    version,
    about = "CLI tool for Baidu Tieba sign-in automation"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    Account {
        #[command(subcommand)]
        command: AccountCommands,
    },
    CheckCookie {
        #[arg(long)]
        account: String,
    },
    Forums {
        #[arg(long)]
        account: String,
    },
    Sign {
        #[arg(long)]
        account: String,
        #[arg(long)]
        forum: Option<String>,
        #[arg(long, default_value_t = false)]
        default_first: bool,
    },
    SignAll {
        #[arg(long)]
        account: String,
        #[arg(long)]
        delay_seconds: Option<u64>,
        #[arg(long)]
        jitter_seconds: Option<u64>,
    },
    Daemon {
        #[arg(long, default_value_t = false)]
        run_on_start: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum AccountCommands {
    Add {
        #[arg(long)]
        name: String,
        #[arg(long)]
        cookie: String,
        #[arg(long, default_value_t = true)]
        enabled: bool,
    },
    List,
}
