use async_trait::async_trait;
use startools_lib::ai::{AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer};
use startools_lib::analysis::analyze_repository;
use startools_lib::domain::UsageRecord;
use startools_lib::error::AppError;
use startools_lib::storage::{Db, RepositoryInput};

fn sample_output(summary: &str, quality_score: i64) -> RepoAnalysisOutput {
    RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["desktop".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["desktop apps".to_string()],
        maturity: "mature".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score,
        activity_score: 88,
        risk_level: "low".to_string(),
        risk_notes: vec!["watch release notes".to_string()],
        adoption_suggestion: "Use for Rust desktop apps".to_string(),
        alternatives_or_related: vec!["Electron".to_string()],
        recommended_for: vec!["Rust teams".to_string()],
        not_recommended_for: vec!["No-Rust teams".to_string()],
    }
}

fn sample_usage() -> UsageRecord {
    UsageRecord {
        input_tokens: Some(100),
        output_tokens: Some(50),
        total_tokens: Some(150),
        input_price_per_million: Some(1.0),
        output_price_per_million: Some(3.0),
    }
}

struct MockAnalyzer {
    output: RepoAnalysisOutput,
    usage: Option<UsageRecord>,
    provider: &'static str,
    model: &'static str,
}

#[async_trait]
impl RepoAnalyzer for MockAnalyzer {
    fn provider(&self) -> &str {
        self.provider
    }

    fn model(&self) -> &str {
        self.model
    }

    async fn analyze_repo(
        &self,
        _input: RepoAnalysisInput,
    ) -> startools_lib::error::AppResult<AiResponse<RepoAnalysisOutput>> {
        Ok(AiResponse {
            output: self.output.clone(),
            usage: self.usage.clone(),
            raw_usage_json: Some(serde_json::json!({ "total_tokens": 150 })),
        })
    }
}

async fn seed_repo(db: &Db) -> i64 {
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 42,
        owner: "tauri-apps".to_string(),
        name: "tauri".to_string(),
        description: Some("Desktop apps".to_string()),
        primary_language: Some("Rust".to_string()),
        stars: 100,
        forks: 10,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
        is_starred: true,
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn repository_analysis_persists_output_and_usage() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Desktop app framework", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    let analysis = db.get_repo_analysis(repo_id).await.unwrap().unwrap();
    assert_eq!(analysis.quality_score, 92);
    assert_eq!(analysis.summary, "Desktop app framework");

    let usage = db.usage_totals().await.unwrap();
    assert_eq!(usage.total_tokens, 150);
}

#[tokio::test]
async fn rerunning_analysis_updates_existing_row() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Desktop app framework", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Updated summary", 75),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    let analysis = db.get_repo_analysis(repo_id).await.unwrap().unwrap();
    assert_eq!(analysis.summary, "Updated summary");
    assert_eq!(analysis.quality_score, 75);

    let (count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM repo_analyses WHERE repository_id = ?1")
            .bind(repo_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn nonexistent_repository_id_returns_error() {
    let db = Db::in_memory().await.unwrap();

    let err = analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("irrelevant", 10),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        999,
    )
    .await
    .unwrap_err();

    assert!(matches!(err, AppError::Storage(_)));
    assert!(err.to_string().contains("repository 999 not found"));
}

#[tokio::test]
async fn usage_none_does_not_create_usage_record() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("No usage output", 80),
            usage: None,
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    let usage = db.usage_totals().await.unwrap();
    assert_eq!(usage.total_tokens, 0);
}

#[tokio::test]
async fn usage_insert_failure_rolls_back_analysis_write() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    sqlx::query(
        r#"CREATE TRIGGER fail_usage_insert
        BEFORE INSERT ON usage_records
        BEGIN
            SELECT RAISE(FAIL, 'forced usage insert failure');
        END;"#,
    )
    .execute(db.pool())
    .await
    .unwrap();

    let err = analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Should roll back", 55),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap_err();

    assert!(matches!(err, AppError::Storage(_)));
    assert!(db.get_repo_analysis(repo_id).await.unwrap().is_none());
}

#[tokio::test]
async fn invalid_analysis_json_schema_returns_storage_error_with_repository_context() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Valid first pass", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    sqlx::query("UPDATE repo_analyses SET analysis_json = ?1 WHERE repository_id = ?2")
        .bind(r#"{"summary":"broken"}"#)
        .bind(repo_id)
        .execute(db.pool())
        .await
        .unwrap();

    let err = db.get_repo_analysis(repo_id).await.unwrap_err();
    assert!(matches!(err, AppError::Storage(_)));
    assert!(err.to_string().contains(&format!("repository {repo_id}")));
    assert!(err.to_string().contains("get repo analysis"));
}

#[tokio::test]
async fn repository_analysis_records_provider_and_model_from_analyzer() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Provider metadata", 90),
            usage: Some(sample_usage()),
            provider: "anthropic",
            model: "claude-test",
        },
        repo_id,
    )
    .await
    .unwrap();

    let row: (String, String) =
        sqlx::query_as("SELECT provider, model FROM usage_records ORDER BY id DESC LIMIT 1")
            .fetch_one(db.pool())
            .await
            .unwrap();

    assert_eq!(row.0, "anthropic");
    assert_eq!(row.1, "claude-test");
}
