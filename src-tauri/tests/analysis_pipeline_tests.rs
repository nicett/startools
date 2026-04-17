use async_trait::async_trait;
use startools_lib::ai::{AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer};
use startools_lib::analysis::analyze_repository;
use startools_lib::domain::UsageRecord;
use startools_lib::storage::{Db, RepositoryInput};

struct MockAnalyzer;

#[async_trait]
impl RepoAnalyzer for MockAnalyzer {
    async fn analyze_repo(
        &self,
        _input: RepoAnalysisInput,
    ) -> startools_lib::error::AppResult<AiResponse<RepoAnalysisOutput>> {
        Ok(AiResponse {
            output: RepoAnalysisOutput {
                summary: "Desktop app framework".to_string(),
                domains: vec!["desktop".to_string()],
                tech_stack: vec!["Rust".to_string()],
                use_cases: vec!["desktop apps".to_string()],
                maturity: "mature".to_string(),
                maintenance_status: "active".to_string(),
                learning_value: "high".to_string(),
                quality_score: 92,
                activity_score: 88,
                risk_level: "low".to_string(),
                risk_notes: vec!["watch release notes".to_string()],
                adoption_suggestion: "Use for Rust desktop apps".to_string(),
                alternatives_or_related: vec!["Electron".to_string()],
                recommended_for: vec!["Rust teams".to_string()],
                not_recommended_for: vec!["No-Rust teams".to_string()],
            },
            usage: Some(UsageRecord {
                input_tokens: Some(100),
                output_tokens: Some(50),
                total_tokens: Some(150),
                input_price_per_million: Some(1.0),
                output_price_per_million: Some(3.0),
            }),
            raw_usage_json: Some(serde_json::json!({ "total_tokens": 150 })),
        })
    }
}

#[tokio::test]
async fn repository_analysis_persists_output_and_usage() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 42,
            owner: "tauri-apps".to_string(),
            name: "tauri".to_string(),
            description: Some("Desktop apps".to_string()),
            primary_language: Some("Rust".to_string()),
            stars: 100,
            forks: 10,
            html_url: "https://github.com/tauri-apps/tauri".to_string(),
        })
        .await
        .unwrap();

    analyze_repository(&db, &MockAnalyzer, repo_id)
        .await
        .unwrap();

    let analysis = db.get_repo_analysis(repo_id).await.unwrap().unwrap();
    assert_eq!(analysis.quality_score, 92);
    assert_eq!(analysis.summary, "Desktop app framework");

    let usage = db.usage_totals().await.unwrap();
    assert_eq!(usage.total_tokens, 150);
}
