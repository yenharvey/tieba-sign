use rand::RngExt;
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct SignOptions {
    pub account_name: String,
    pub forum_id: Option<u64>,
    pub forum_name: Option<String>,
    pub trigger: String,
}

#[derive(Debug, Clone, Copy)]
pub struct DelayPolicy {
    pub base_seconds: u64,
    pub jitter_seconds: u64,
}

impl DelayPolicy {
    pub fn sample(self) -> u64 {
        if self.jitter_seconds == 0 {
            self.base_seconds
        } else {
            self.base_seconds + rand::rng().random_range(0..=self.jitter_seconds)
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SignStatus {
    Running,
    Success,
    Failed,
}

impl SignStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Success => "success",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SignRunResult {
    pub job_id: String,
    pub account_name: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct SignAllResult {
    pub job_id: String,
    pub account_name: String,
    pub total: usize,
    pub success: usize,
    pub failed: usize,
    pub skipped: usize,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct SignForumResult {
    pub job_id: String,
    pub account_name: String,
    pub forum_name: String,
    pub status: String,
    pub error_code: Option<String>,
    pub message: String,
}
