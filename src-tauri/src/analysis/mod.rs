pub mod collections;

use crate::ai::{RepoAnalysisInput, RepoAnalyzer};
use crate::error::{AppError, AppResult};
use crate::storage::{Db, UsageInput};

pub use collections::{upsert_collection_draft, CollectionDraft, CollectionItemDraft};

pub async fn analyze_repository<A: RepoAnalyzer>(
    db: &Db,
    analyzer: &A,
    repository_id: i64,
) -> AppResult<()> {
    let repo = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;

    let input = RepoAnalysisInput {
        owner: repo.owner,
        name: repo.name,
        description: repo.description,
        topics: vec![],
        primary_language: repo.primary_language,
        stars: repo.stars,
        forks: repo.forks,
        license: None,
        readme_summary: None,
        activity_summary: None,
    };

    let response = analyzer.analyze_repo(input).await?;
    let usage_input = response.usage.map(|usage| UsageInput {
            task_id: None,
            provider: "mock".to_string(),
            model: "mock".to_string(),
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            total_tokens: usage.total_tokens,
            raw_usage_json: response.raw_usage_json,
            input_price_per_million: usage.input_price_per_million,
            output_price_per_million: usage.output_price_per_million,
        });
    db.save_repo_analysis_result(repository_id, &response.output, usage_input)
        .await?;

    Ok(())
}
