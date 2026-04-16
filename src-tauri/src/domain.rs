use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    SyncStars,
    FetchRepoContext,
    AnalyzeRepo,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub github_login: String,
    pub github_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Repository {
    pub id: i64,
    pub account_id: i64,
    pub github_id: i64,
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub html_url: String,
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
        Some((input_tokens / 1_000_000.0 * input_price) + (output_tokens / 1_000_000.0 * output_price))
    }
}
