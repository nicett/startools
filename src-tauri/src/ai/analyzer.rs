use async_trait::async_trait;

use crate::domain::UsageRecord;
use crate::error::AppResult;

use super::models::{RepoAnalysisInput, RepoAnalysisOutput};

#[derive(Debug, Clone)]
pub struct AiResponse<T> {
    pub output: T,
    pub usage: Option<UsageRecord>,
    pub raw_usage_json: Option<serde_json::Value>,
}

#[async_trait]
pub trait RepoAnalyzer: Send + Sync {
    fn provider(&self) -> &str;
    fn model(&self) -> &str;

    async fn analyze_repo(
        &self,
        input: RepoAnalysisInput,
    ) -> AppResult<AiResponse<RepoAnalysisOutput>>;
}
