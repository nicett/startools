use async_trait::async_trait;
use startools_lib::error::{AppError, AppResult};
use startools_lib::search::ai_finder::{
    run_ai_finder_payload, run_ai_finder_payload_with_vector_store, AiFinderInput,
};
use startools_lib::search::{VectorSearchHit, VectorStore, VectorUpsert};
use startools_lib::storage::{repositories::RepositoryListInput, Db, RepositoryInput};
use std::sync::{Arc, Mutex};

fn sample_repository_input(
    account_id: i64,
    github_id: i64,
    full_name: &str,
    description: Option<&str>,
    topics: Vec<&str>,
    language: Option<&str>,
    starred_at: &str,
    pushed_at: &str,
) -> RepositoryInput {
    let (owner_login, name) = full_name
        .split_once('/')
        .expect("sample repository full_name should contain owner/name");

    RepositoryInput {
        account_id,
        github_id,
        name: name.to_string(),
        full_name: full_name.to_string(),
        owner_login: owner_login.to_string(),
        owner_type: Some("Organization".to_string()),
        description: description.map(str::to_string),
        topics: topics.into_iter().map(str::to_string).collect(),
        language: language.map(str::to_string),
        license: Some("MIT".to_string()),
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: None,
        stargazers_count: 100,
        watchers_count: 100,
        forks_count: 10,
        open_issues_count: Some(3),
        size: Some(1234),
        starred_at: Some(starred_at.to_string()),
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-04-01T00:00:00Z".to_string()),
        pushed_at: Some(pushed_at.to_string()),
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: format!("https://github.com/{full_name}"),
        is_starred: true,
    }
}

fn sample_output(summary: &str, quality_score: i64) -> startools_lib::ai::RepoAnalysisOutput {
    startools_lib::ai::RepoAnalysisOutput {
        summary: summary.to_string(),
        domains: vec!["desktop".to_string()],
        tech_stack: vec!["Rust".to_string()],
        use_cases: vec!["desktop apps".to_string()],
        maturity: "mature".to_string(),
        maintenance_status: "active".to_string(),
        learning_value: "high".to_string(),
        quality_score,
        activity_score: 91,
        risk_level: "low".to_string(),
        risk_notes: vec!["watch release notes".to_string()],
        adoption_suggestion: "Use for Rust desktop apps".to_string(),
        alternatives_or_related: vec!["Electron".to_string()],
        recommended_for: vec!["Rust teams".to_string()],
        not_recommended_for: vec!["No-Rust teams".to_string()],
    }
}

async fn seeded_db() -> Db {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let react_repo = db
        .upsert_repository(sample_repository_input(
            account_id,
            101,
            "octo/react-components",
            Some("React-oriented component library for dashboards"),
            vec!["react", "ui", "components"],
            Some("TypeScript"),
            "2026-04-01T10:00:00Z",
            "2026-04-16T00:00:00Z",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(
        react_repo,
        &sample_output("React-oriented UI kit with reusable components", 92),
    )
    .await
    .unwrap();

    let frameworkless_repo = db
        .upsert_repository(sample_repository_input(
            account_id,
            102,
            "octo/frameworkless-ui",
            Some("Framework-agnostic UI primitives and controls"),
            vec!["ui", "primitives"],
            Some("Rust"),
            "2026-04-02T10:00:00Z",
            "2026-04-15T00:00:00Z",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(
        frameworkless_repo,
        &sample_output(
            "Headless component primitives that stay framework-agnostic",
            87,
        ),
    )
    .await
    .unwrap();

    let unrelated_repo = db
        .upsert_repository(sample_repository_input(
            account_id,
            103,
            "octo/cli-tools",
            Some("Command-line utilities for repository automation"),
            vec!["cli"],
            Some("Rust"),
            "2026-04-03T10:00:00Z",
            "2026-04-10T00:00:00Z",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(
        unrelated_repo,
        &sample_output("CLI utilities for repository automation", 64),
    )
    .await
    .unwrap();

    db
}

#[derive(Clone, Default)]
struct FakeVectorStore {
    upserts: Arc<Mutex<Vec<VectorUpsert>>>,
    hits: Vec<VectorSearchHit>,
}

#[derive(Clone, Default)]
struct QueryCapturingVectorStore {
    queries: Arc<Mutex<Vec<String>>>,
    hits_by_query: std::collections::HashMap<String, Vec<VectorSearchHit>>,
}

#[async_trait]
impl VectorStore for FakeVectorStore {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()> {
        self.upserts
            .lock()
            .map_err(|err| AppError::Search(format!("capture vector upsert: {err}")))?
            .push(input);
        Ok(())
    }

    async fn search(&self, _query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        Ok(self.hits.iter().take(limit).cloned().collect())
    }
}

#[async_trait]
impl VectorStore for QueryCapturingVectorStore {
    async fn upsert_text(&self, _input: VectorUpsert) -> AppResult<()> {
        Ok(())
    }

    async fn search(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        self.queries
            .lock()
            .map_err(|err| AppError::Search(format!("capture query: {err}")))?
            .push(query.to_string());
        Ok(self
            .hits_by_query
            .get(query)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .take(limit)
            .collect())
    }
}

#[tokio::test]
async fn ai_finder_returns_ranked_candidates_without_clarification_round() {
    let db = seeded_db().await;

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "react ui library".to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert_eq!(payload.primary_path_locale.as_deref(), Some("en"));
    assert!(!payload.candidates.is_empty());
    assert_eq!(payload.candidates[0].full_name, "octo/react-components");
    assert!(!payload.candidates[0].primary_reason.is_empty());
    assert!(!payload.candidates[0].reason_groups.is_empty());
}

#[tokio::test]
async fn ai_finder_groups_match_reasons_for_ranked_candidates() {
    let db = seeded_db().await;

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "react ui library".to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await
    .unwrap();

    assert!(!payload.candidates.is_empty());

    let first = &payload.candidates[0];
    assert_eq!(first.full_name, "octo/react-components");
    assert!(first.score > 0);
    assert!(!first.primary_reason.is_empty());
    assert!(!first.reason_groups.is_empty());
    assert!(first
        .reason_groups
        .iter()
        .any(|group| !group.reasons.is_empty()));
    assert!(first
        .reason_groups
        .iter()
        .any(|group| group.kind == "metadata" || group.kind == "topic"));

    if let Some(second) = payload.candidates.get(1) {
        assert!(first.score >= second.score);
        assert!(!second.primary_reason.is_empty());
    }
}

#[tokio::test]
async fn ai_finder_ignores_clarification_answer_and_keeps_returning_results() {
    let db = seeded_db().await;

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "ui library".to_string(),
            clarification_answer: Some("framework-agnostic".to_string()),
            locale: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert!(!payload.candidates.is_empty());
}

#[tokio::test]
async fn ai_finder_ignores_noisy_low_signal_tokens() {
    let db = seeded_db().await;

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "I don't know".to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert!(payload.candidates.is_empty());
}

#[tokio::test]
async fn ai_finder_can_return_semantic_matches_without_indexing_during_query() {
    let db = seeded_db().await;
    let account = db.current_account().await.unwrap().unwrap();
    let repositories = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await
        .unwrap();
    let frameworkless_repository_id = repositories
        .iter()
        .find(|repository| repository.full_name == "octo/frameworkless-ui")
        .map(|repository| repository.id)
        .unwrap();
    let vector_store = FakeVectorStore {
        upserts: Arc::new(Mutex::new(Vec::new())),
        hits: vec![VectorSearchHit {
            vector_doc_id: format!(
                "repository:{frameworkless_repository_id}:repo_analysis_summary"
            ),
            score: Some(0.93),
        }],
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "\u{65e0}\u{6837}\u{5f0f}\u{7ec4}\u{4ef6}\u{539f}\u{8bed}".to_string(),
            clarification_answer: None,
            locale: None,
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "semantic");
    assert_eq!(payload.primary_path_locale.as_deref(), Some("zh-CN"));
    assert_eq!(payload.candidates.len(), 1);
    assert_eq!(payload.candidates[0].full_name, "octo/frameworkless-ui");
    assert!(payload.candidates[0].primary_reason.contains("Semantic"));
    assert!(payload.candidates[0]
        .reason_groups
        .iter()
        .any(|group| group.kind == "semantic"));

    let upserts = vector_store.upserts.lock().unwrap();
    assert_eq!(upserts.len(), 0);

    let docs = db
        .vector_documents_for_entity("repository", frameworkless_repository_id)
        .await
        .unwrap();
    assert!(docs.is_empty());
}

#[tokio::test]
async fn chinese_ai_finder_uses_english_expansion_when_direct_results_are_empty() {
    let db = seeded_db().await;
    let account = db.current_account().await.unwrap().unwrap();
    let repositories = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await
        .unwrap();
    let frameworkless_repository_id = repositories
        .iter()
        .find(|repository| repository.full_name == "octo/frameworkless-ui")
        .map(|repository| repository.id)
        .unwrap();

    let expanded_query = "framework agnostic ui primitives components";
    let mut hits_by_query = std::collections::HashMap::new();
    hits_by_query.insert(
        expanded_query.to_string(),
        vec![VectorSearchHit {
            vector_doc_id: format!(
                "repository:{frameworkless_repository_id}:repo_analysis_summary"
            ),
            score: Some(0.91),
        }],
    );
    let vector_store = QueryCapturingVectorStore {
        queries: Arc::new(Mutex::new(Vec::new())),
        hits_by_query,
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "\u{65e0}\u{6846}\u{67b6}UI\u{7ec4}\u{4ef6}".to_string(),
            clarification_answer: None,
            locale: Some("en-US".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(payload.candidates[0].full_name, "octo/frameworkless-ui");
    assert_eq!(payload.primary_path_locale.as_deref(), Some("zh-CN"));
    assert!(payload.query_expansion_used);
    assert_eq!(payload.expanded_query.as_deref(), Some(expanded_query));

    let queries = vector_store.queries.lock().unwrap();
    assert_eq!(queries[0], "\u{65e0}\u{6846}\u{67b6}UI\u{7ec4}\u{4ef6}");
    assert_eq!(queries[1], expanded_query);
}

#[tokio::test]
async fn chinese_ai_finder_uses_english_expansion_without_vector_store_when_basic_results_are_empty(
) {
    let db = seeded_db().await;

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "\u{6846}\u{67b6}\u{65e0}\u{5173}\u{7684}UI\u{539f}\u{8bed}".to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert_eq!(payload.primary_path_locale.as_deref(), Some("zh-CN"));
    assert!(payload.query_expansion_used);
    assert_eq!(
        payload.expanded_query.as_deref(),
        Some("framework agnostic ui primitives")
    );
    assert!(!payload.candidates.is_empty());
    assert_eq!(payload.candidates[0].full_name, "octo/frameworkless-ui");
}

#[tokio::test]
async fn ai_finder_uses_detected_english_query_over_chinese_locale_for_primary_path_metadata() {
    let db = seeded_db().await;

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "tauri desktop app".to_string(),
            clarification_answer: None,
            locale: Some("zh-CN".to_string()),
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.primary_path_locale.as_deref(), Some("en"));
}

#[tokio::test]
async fn chinese_ai_finder_merges_primary_and_expansion_candidates() {
    let db = seeded_db().await;
    let account = db.current_account().await.unwrap().unwrap();
    let repositories = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await
        .unwrap();
    let react_repository_id = repositories
        .iter()
        .find(|repository| repository.full_name == "octo/react-components")
        .map(|repository| repository.id)
        .unwrap();
    let frameworkless_repository_id = repositories
        .iter()
        .find(|repository| repository.full_name == "octo/frameworkless-ui")
        .map(|repository| repository.id)
        .unwrap();

    let direct_query = "\u{65e0}\u{6846}\u{67b6}\u{7ec4}\u{4ef6}";
    let expanded_query = "framework agnostic primitives components";
    let mut hits_by_query = std::collections::HashMap::new();
    hits_by_query.insert(
        direct_query.to_string(),
        vec![VectorSearchHit {
            vector_doc_id: format!("repository:{react_repository_id}:repo_analysis_summary"),
            score: Some(0.20),
        }],
    );
    hits_by_query.insert(
        expanded_query.to_string(),
        vec![VectorSearchHit {
            vector_doc_id: format!(
                "repository:{frameworkless_repository_id}:repo_analysis_summary"
            ),
            score: Some(0.91),
        }],
    );
    let vector_store = QueryCapturingVectorStore {
        queries: Arc::new(Mutex::new(Vec::new())),
        hits_by_query,
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: direct_query.to_string(),
            clarification_answer: None,
            locale: Some("en-US".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(payload.primary_path_locale.as_deref(), Some("zh-CN"));
    assert!(payload.query_expansion_used);
    assert_eq!(payload.expanded_query.as_deref(), Some(expanded_query));
    assert_eq!(
        payload
            .candidates
            .iter()
            .map(|candidate| candidate.full_name.as_str())
            .collect::<Vec<_>>(),
        vec!["octo/frameworkless-ui", "octo/react-components"]
    );

    let queries = vector_store.queries.lock().unwrap();
    assert_eq!(queries.as_slice(), [direct_query, expanded_query]);
}

#[tokio::test]
async fn chinese_ai_finder_promotes_duplicate_repository_from_expansion_merge() {
    let db = seeded_db().await;
    let account = db.current_account().await.unwrap().unwrap();
    let repositories = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await
        .unwrap();
    let frameworkless_repository_id = repositories
        .iter()
        .find(|repository| repository.full_name == "octo/frameworkless-ui")
        .map(|repository| repository.id)
        .unwrap();

    let direct_query = "\u{65e0}\u{6846}\u{67b6}rust";
    let expanded_query = "framework agnostic rust";
    let mut hits_by_query = std::collections::HashMap::new();
    hits_by_query.insert(
        expanded_query.to_string(),
        vec![VectorSearchHit {
            vector_doc_id: format!(
                "repository:{frameworkless_repository_id}:repo_analysis_summary"
            ),
            score: Some(0.95),
        }],
    );
    let vector_store = QueryCapturingVectorStore {
        queries: Arc::new(Mutex::new(Vec::new())),
        hits_by_query,
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: direct_query.to_string(),
            clarification_answer: None,
            locale: Some("zh-TW".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(payload.primary_path_locale.as_deref(), Some("zh-CN"));
    assert!(payload.query_expansion_used);
    assert_eq!(payload.expanded_query.as_deref(), Some(expanded_query));
    let candidate = payload
        .candidates
        .iter()
        .find(|candidate| candidate.full_name == "octo/frameworkless-ui")
        .unwrap();
    assert_eq!(candidate.full_name, "octo/frameworkless-ui");
    assert!(candidate.score >= 38);
    assert!(candidate.primary_reason.contains("Semantic"));
    assert!(candidate
        .reason_groups
        .iter()
        .any(|group| group.kind == "semantic"));
    assert!(candidate
        .reason_groups
        .iter()
        .any(|group| group.kind == "metadata"));
}
