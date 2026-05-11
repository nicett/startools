use async_trait::async_trait;
use startools_lib::error::{AppError, AppResult};
use startools_lib::search::ai_finder::{
    run_ai_finder_payload, run_ai_finder_payload_for_account,
    run_ai_finder_payload_with_vector_store, AiFinderInput,
};
use startools_lib::search::repository_indexer::repository_scope_from_vector_doc_id;
use startools_lib::search::{VectorSearchHit, VectorStore, VectorUpsert};
use startools_lib::storage::{
    repositories::RepositoryListInput, Db, RepositoryInput, SettingsInput,
};
use std::sync::{Arc, Mutex};

#[allow(clippy::too_many_arguments)]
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
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token".to_string()),
        active_account_id: Some(account_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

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
    limits: Arc<Mutex<Vec<usize>>>,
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
        self.limits
            .lock()
            .map_err(|err| AppError::Search(format!("capture limit: {err}")))?
            .push(limit);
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
async fn ai_finder_can_search_mounted_account_without_account_db_current_account() {
    let db = Db::in_memory().await.unwrap();
    let mounted_account_id = 124;
    let repository_id = db
        .upsert_repository(sample_repository_input(
            mounted_account_id,
            201,
            "mounted/react-admin",
            Some("React admin dashboard components"),
            vec!["react", "admin", "dashboard"],
            Some("TypeScript"),
            "2026-04-05T10:00:00Z",
            "2026-04-18T00:00:00Z",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(
        repository_id,
        &sample_output("React admin dashboard toolkit", 91),
    )
    .await
    .unwrap();

    let payload = run_ai_finder_payload_for_account(
        &db,
        mounted_account_id,
        AiFinderInput {
            query: "react admin dashboard".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
        None,
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert_eq!(payload.candidates.len(), 1);
    assert_eq!(payload.candidates[0].full_name, "mounted/react-admin");
}

#[tokio::test]
async fn ai_finder_infers_single_repository_account_when_current_account_is_missing() {
    let db = Db::in_memory().await.unwrap();
    let account_id = 124;
    let repository_id = db
        .upsert_repository(sample_repository_input(
            account_id,
            202,
            "inferred/react-admin",
            Some("React admin dashboard components"),
            vec!["react", "admin", "dashboard"],
            Some("TypeScript"),
            "2026-04-05T10:00:00Z",
            "2026-04-18T00:00:00Z",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(
        repository_id,
        &sample_output("React admin dashboard toolkit", 91),
    )
    .await
    .unwrap();

    let payload = run_ai_finder_payload(
        &db,
        AiFinderInput {
            query: "react admin dashboard".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.search_mode, "basic");
    assert_eq!(payload.candidates.len(), 1);
    assert_eq!(payload.candidates[0].full_name, "inferred/react-admin");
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

    {
        let upserts = vector_store.upserts.lock().unwrap();
        assert_eq!(upserts.len(), 0);
    }

    let docs = db
        .vector_documents_for_entity("repository", frameworkless_repository_id)
        .await
        .unwrap();
    assert!(docs.is_empty());
}

#[tokio::test]
async fn ai_finder_ignores_semantic_hits_for_other_accounts() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(alpha_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();

    let alpha_repo = db
        .upsert_repository(sample_repository_input(
            alpha_id,
            101,
            "alpha/ui-kit",
            Some("Alpha UI kit"),
            vec!["ui"],
            Some("Rust"),
            "2026-04-01T00:00:00Z",
            "2026-04-10T00:00:00Z",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(alpha_repo, &sample_output("Alpha UI analysis", 88))
        .await
        .unwrap();

    let vector_store = FakeVectorStore {
        upserts: Arc::new(Mutex::new(Vec::new())),
        hits: vec![VectorSearchHit {
            vector_doc_id: format!(
                "account:{beta_id}:repository:{alpha_repo}:repo_analysis_summary"
            ),
            score: Some(0.98),
        }],
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "nonexistentsemanticterm".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert!(payload.candidates.is_empty());
}

#[tokio::test]
async fn ai_finder_accepts_legacy_vector_ids_for_active_account_repositories() {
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
            score: Some(0.91),
        }],
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "framework agnostic ui".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert!(payload
        .candidates
        .iter()
        .any(|candidate| candidate.id == frameworkless_repository_id));
}

#[test]
fn repository_scope_parser_handles_account_scoped_and_legacy_vector_ids() {
    assert_eq!(
        repository_scope_from_vector_doc_id("account:7:repository:42:repo_analysis_summary"),
        Some((Some(7), 42))
    );
    assert_eq!(
        repository_scope_from_vector_doc_id("repository:42:repo_analysis_summary"),
        Some((None, 42))
    );
}

#[tokio::test]
async fn ai_finder_prefers_active_account_scoped_hit_over_foreign_scoped_duplicate() {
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
    let foreign_account_id = account.id + 999;

    let vector_store = FakeVectorStore {
        upserts: Arc::new(Mutex::new(Vec::new())),
        hits: vec![
            VectorSearchHit {
                vector_doc_id: format!(
                    "account:{foreign_account_id}:repository:{frameworkless_repository_id}:repo_analysis_summary"
                ),
                score: Some(0.99),
            },
            VectorSearchHit {
                vector_doc_id: format!(
                    "account:{}:repository:{frameworkless_repository_id}:repo_analysis_summary",
                    account.id
                ),
                score: Some(0.51),
            },
        ],
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "nonexistentsemanticterm".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(payload.candidates.len(), 1);
    assert_eq!(payload.candidates[0].id, frameworkless_repository_id);
    assert!(payload.candidates[0].primary_reason.contains("51%"));
    assert!(!payload.candidates[0].primary_reason.contains("99%"));
}

#[tokio::test]
async fn ai_finder_overfetches_semantic_hits_before_account_filtering() {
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
    let foreign_account_id = account.id + 999;

    let mut hits = Vec::new();
    for _ in 0..20 {
        hits.push(VectorSearchHit {
            vector_doc_id: format!(
                "account:{foreign_account_id}:repository:{frameworkless_repository_id}:repo_analysis_summary"
            ),
            score: Some(0.99),
        });
    }
    hits.push(VectorSearchHit {
        vector_doc_id: format!(
            "account:{}:repository:{frameworkless_repository_id}:repo_analysis_summary",
            account.id
        ),
        score: Some(0.67),
    });

    let vector_store = FakeVectorStore {
        upserts: Arc::new(Mutex::new(Vec::new())),
        hits,
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "nonexistentsemanticterm".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(payload.candidates.len(), 1);
    assert_eq!(payload.candidates[0].id, frameworkless_repository_id);
    assert!(payload.candidates[0].primary_reason.contains("67%"));
}

#[tokio::test]
async fn ai_finder_semantic_fetch_limit_scales_with_candidate_count() {
    let db = seeded_db().await;
    let vector_store = QueryCapturingVectorStore {
        queries: Arc::new(Mutex::new(Vec::new())),
        limits: Arc::new(Mutex::new(Vec::new())),
        hits_by_query: std::collections::HashMap::new(),
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "nonexistentsemanticterm".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert!(payload.candidates.is_empty());

    let limits = vector_store.limits.lock().unwrap();
    assert_eq!(limits.as_slice(), &[25]);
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
        limits: Arc::new(Mutex::new(Vec::new())),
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
        limits: Arc::new(Mutex::new(Vec::new())),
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
async fn chinese_ai_finder_runs_english_expansion_even_when_direct_chinese_hit_is_strong() {
    let db = seeded_db().await;
    let account = db.current_account().await.unwrap().unwrap();
    let chinese_repository_id = db
        .upsert_repository(sample_repository_input(
            account.id,
            104,
            "octo/chinese-ui-notes",
            Some("\u{4e2d}\u{6587} UI \u{7ec4}\u{4ef6}\u{5e93}\u{8bf4}\u{660e}"),
            vec!["ui"],
            Some("TypeScript"),
            "2026-04-04T10:00:00Z",
            "2026-04-12T00:00:00Z",
        ))
        .await
        .unwrap();
    db.upsert_repo_analysis(
        chinese_repository_id,
        &sample_output(
            "\u{4e2d}\u{6587} README \u{4ecb}\u{7ecd}\u{7684} UI \u{7ec4}\u{4ef6}\u{96c6}",
            80,
        ),
    )
    .await
    .unwrap();

    let repositories = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await
        .unwrap();
    let frameworkless_repository_id = repositories
        .iter()
        .find(|repository| repository.full_name == "octo/frameworkless-ui")
        .map(|repository| repository.id)
        .unwrap();

    let direct_query = "\u{65e0}\u{6846}\u{67b6}UI\u{7ec4}\u{4ef6}";
    let expanded_query = "framework agnostic ui primitives components";
    let mut hits_by_query = std::collections::HashMap::new();
    hits_by_query.insert(
        direct_query.to_string(),
        vec![VectorSearchHit {
            vector_doc_id: format!("repository:{chinese_repository_id}:repo_analysis_summary"),
            score: Some(0.98),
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
        limits: Arc::new(Mutex::new(Vec::new())),
        hits_by_query,
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: direct_query.to_string(),
            clarification_answer: None,
            locale: Some("zh-CN".to_string()),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert!(payload.query_expansion_used);
    assert_eq!(payload.expanded_query.as_deref(), Some(expanded_query));
    assert_eq!(payload.candidates[0].full_name, "octo/frameworkless-ui");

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
        limits: Arc::new(Mutex::new(Vec::new())),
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
