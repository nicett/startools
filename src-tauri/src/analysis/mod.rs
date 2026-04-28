pub mod collections;

use crate::ai::{RepoAnalysisInput, RepoAnalyzer};
use crate::error::{AppError, AppResult};
use crate::search::repository_indexer::{
    enqueue_repository_vector_index, enqueue_repository_vector_index_for_model,
};
use crate::storage::{Db, UsageInput};

pub use collections::{upsert_collection_draft, CollectionDraft, CollectionItemDraft};

pub async fn analyze_repository<A: RepoAnalyzer + ?Sized>(
    db: &Db,
    analyzer: &A,
    repository_id: i64,
) -> AppResult<()> {
    analyze_repository_with_index_options(db, analyzer, repository_id, false).await
}

pub async fn analyze_repository_with_index_options<A: RepoAnalyzer + ?Sized>(
    db: &Db,
    analyzer: &A,
    repository_id: i64,
    force_vector_reindex: bool,
) -> AppResult<()> {
    analyze_repository_with_embedding_index_options(
        db,
        analyzer,
        repository_id,
        force_vector_reindex,
        None,
        None,
    )
    .await
}

pub async fn analyze_repository_with_embedding_index_options<A: RepoAnalyzer + ?Sized>(
    db: &Db,
    analyzer: &A,
    repository_id: i64,
    force_vector_reindex: bool,
    embedding_provider: Option<&str>,
    embedding_model: Option<&str>,
) -> AppResult<()> {
    let repo = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;

    let input = RepoAnalysisInput {
        owner: repo.owner_login,
        name: repo.name,
        description: repo.description,
        topics: repo.topics,
        primary_language: repo.language,
        stars: repo.stargazers_count,
        forks: repo.forks_count,
        license: repo.license,
        readme_summary: None,
        activity_summary: None,
    };

    let response = analyzer.analyze_repo(input).await?;
    let usage_input = response.usage.map(|usage| UsageInput {
        task_id: None,
        provider: analyzer.provider().to_string(),
        model: analyzer.model().to_string(),
        input_tokens: usage.input_tokens,
        output_tokens: usage.output_tokens,
        total_tokens: usage.total_tokens,
        raw_usage_json: response.raw_usage_json,
        input_price_per_million: usage.input_price_per_million,
        output_price_per_million: usage.output_price_per_million,
    });
    db.save_repo_analysis_result(repository_id, &response.output, usage_input)
        .await?;
    match (
        embedding_provider
            .map(str::trim)
            .filter(|value| !value.is_empty()),
        embedding_model
            .map(str::trim)
            .filter(|value| !value.is_empty()),
    ) {
        (Some(provider), Some(model)) => {
            enqueue_repository_vector_index_for_model(
                db,
                repository_id,
                provider,
                model,
                force_vector_reindex,
            )
            .await?;
        }
        _ => {
            enqueue_repository_vector_index(db, repository_id, force_vector_reindex).await?;
        }
    }

    Ok(())
}
