use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    SyncStars,
    FetchRepoContext,
    AnalyzeRepo,
    BuildRepoVectorIndex,
    EmbedRepoAnalysis,
    EmbedReadmeSummary,
    GenerateCollections,
    SummarizeCollection,
    EmbedCollectionSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Paused,
}

impl TaskStatus {
    pub fn recovered_after_startup(self) -> Self {
        match self {
            Self::Running => Self::Pending,
            other => other,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub github_login: String,
    #[serde(skip_serializing)]
    pub github_token: String,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Account")
            .field("id", &self.id)
            .field("github_login", &self.github_login)
            .field("github_token", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Repository {
    pub id: i64,
    pub account_id: i64,
    pub github_id: i64,
    pub name: String,
    pub full_name: String,
    pub owner_login: String,
    pub owner_type: Option<String>,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub language: Option<String>,
    pub license: Option<String>,
    pub visibility: Option<String>,
    pub archived: Option<bool>,
    pub disabled: Option<bool>,
    pub is_fork: Option<bool>,
    pub default_branch: Option<String>,
    pub homepage: Option<String>,
    pub stargazers_count: i64,
    pub watchers_count: i64,
    pub forks_count: i64,
    pub open_issues_count: Option<i64>,
    pub size: Option<i64>,
    pub starred_at: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub pushed_at: Option<String>,
    pub has_issues: Option<bool>,
    pub has_discussions: Option<bool>,
    pub has_wiki: Option<bool>,
    pub has_pages: Option<bool>,
    pub html_url: String,
    pub is_starred: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageRecord {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

impl UsageRecord {
    pub fn estimated_cost_usd(&self) -> Option<f64> {
        let input_tokens = self.input_tokens? as f64;
        let output_tokens = self.output_tokens? as f64;
        let input_price = self.input_price_per_million?;
        let output_price = self.output_price_per_million?;
        Some(
            (input_tokens / 1_000_000.0 * input_price)
                + (output_tokens / 1_000_000.0 * output_price),
        )
    }
}
