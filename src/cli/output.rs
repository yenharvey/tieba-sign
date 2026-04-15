use std::io::{self, Write};

use anyhow::{Context, Result};
use tracing::{error, info, warn};

use crate::domain::account::AccountRecord;
use crate::domain::sign::{DelayPolicy, SignAllResult, SignRunResult};
use crate::services::tieba::dto::FollowedForum;

pub fn print_accounts(accounts: &[AccountRecord]) {
    if accounts.is_empty() {
        println!("No accounts configured.");
        return;
    }

    for account in accounts {
        println!(
            "{name}\tuser={user}\tuid={uid}\ttieba_uid={tieba_uid}\tdisplay={display}\tportrait={portrait}\tcookie_hash={cookie_hash}\tenabled={enabled}\tlast_status={status}\tupdated_at={updated_at}",
            name = account.name,
            user = account.user_name.as_deref().unwrap_or("-"),
            uid = account
                .user_id
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            tieba_uid = account
                .tieba_uid
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            display = account.display_name.as_deref().unwrap_or("-"),
            portrait = account.portrait.as_deref().unwrap_or("-"),
            cookie_hash = account
                .cookie_hash
                .as_deref()
                .map(|hash| &hash[..8.min(hash.len())])
                .unwrap_or("-"),
            enabled = account.enabled,
            status = account.last_status.as_deref().unwrap_or("never-run"),
            updated_at = account.updated_at,
        );
    }
}

pub fn print_forums(forums: &[FollowedForum]) {
    if forums.is_empty() {
        println!("No followed forums found.");
        return;
    }

    for (index, forum) in forums.iter().enumerate() {
        println!(
            "{index}\t{name}\tfid={fid}\tsigned={signed}\tlevel={level}\tcont_sign={cont_sign}",
            index = index + 1,
            name = forum.forum_name,
            fid = forum.forum_id,
            signed = forum.is_sign_in,
            level = forum.user_level,
            cont_sign = forum.cont_sign_num,
        );
    }
}

pub fn select_forum_interactively(forums: &[FollowedForum]) -> Result<FollowedForum> {
    println!("Followed forums:");
    for (index, forum) in forums.iter().enumerate() {
        println!(
            "{index}. {name} (fid={fid}, signed={signed}, level={level})",
            index = index + 1,
            name = forum.forum_name,
            fid = forum.forum_id,
            signed = forum.is_sign_in,
            level = forum.user_level,
        );
    }

    print!("Choose a forum number to sign: ");
    io::stdout().flush().context("failed to flush stdout")?;

    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .context("failed to read forum selection")?;

    let selected = input
        .trim()
        .parse::<usize>()
        .context("forum selection must be a number")?;
    let index = selected
        .checked_sub(1)
        .context("forum selection must start at 1")?;

    forums
        .get(index)
        .cloned()
        .with_context(|| format!("forum selection `{selected}` is out of range"))
}

pub fn report_single_sign(result: &SignRunResult) {
    match result.status.as_str() {
        "success" => info!(
            account = %result.account_name,
            status = %result.status,
            job_id = %result.job_id,
            message = %result.message,
            "sign command completed"
        ),
        "failed" => error!(
            account = %result.account_name,
            status = %result.status,
            job_id = %result.job_id,
            message = %result.message,
            "sign command failed"
        ),
        _ => warn!(
            account = %result.account_name,
            status = %result.status,
            job_id = %result.job_id,
            message = %result.message,
            "sign command completed with non-success status"
        ),
    }
}

pub fn report_bulk_sign(result: &SignAllResult, delay_policy: DelayPolicy) {
    if result.failed == 0 {
        info!(
            account = %result.account_name,
            job_id = %result.job_id,
            total = result.total,
            success = result.success,
            failed = result.failed,
            base_delay_seconds = delay_policy.base_seconds,
            jitter_seconds = delay_policy.jitter_seconds,
            "bulk sign command completed"
        );
    } else {
        error!(
            account = %result.account_name,
            job_id = %result.job_id,
            total = result.total,
            success = result.success,
            failed = result.failed,
            base_delay_seconds = delay_policy.base_seconds,
            jitter_seconds = delay_policy.jitter_seconds,
            "bulk sign command completed with failures"
        );
    }
}
