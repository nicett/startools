use startools_lib::analysis::{upsert_collection_draft, CollectionDraft, CollectionItemDraft};
use startools_lib::storage::{Db, RepositoryInput};

fn sample_repository_input(
    account_id: i64,
    github_id: i64,
    owner_login: &str,
    name: &str,
) -> RepositoryInput {
    RepositoryInput {
        account_id,
        github_id,
        name: name.to_string(),
        full_name: format!("{owner_login}/{name}"),
        owner_login: owner_login.to_string(),
        owner_type: Some("Organization".to_string()),
        description: None,
        topics: vec!["rust".to_string()],
        language: Some("Rust".to_string()),
        license: None,
        visibility: Some("public".to_string()),
        archived: Some(false),
        disabled: Some(false),
        is_fork: Some(false),
        default_branch: Some("main".to_string()),
        homepage: None,
        stargazers_count: 1,
        watchers_count: 1,
        forks_count: 1,
        open_issues_count: None,
        size: None,
        starred_at: None,
        created_at: Some("2020-01-01T00:00:00Z".to_string()),
        updated_at: Some("2026-01-01T00:00:00Z".to_string()),
        pushed_at: None,
        has_issues: Some(true),
        has_discussions: Some(false),
        has_wiki: Some(true),
        has_pages: Some(false),
        html_url: format!("https://github.com/{owner_login}/{name}"),
        is_starred: true,
    }
}

async fn seed_repository(db: &Db, account_id: i64, github_id: i64, owner: &str, name: &str) -> i64 {
    db.upsert_repository(sample_repository_input(account_id, github_id, owner, name))
        .await
        .unwrap()
}

fn draft(
    title: &str,
    description: &str,
    summary_json: serde_json::Value,
    items: Vec<CollectionItemDraft>,
) -> CollectionDraft {
    CollectionDraft {
        title: title.to_string(),
        description: description.to_string(),
        summary_json,
        items,
    }
}

#[tokio::test]
async fn collection_draft_persists_summary_and_items() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = seed_repository(&db, account_id, 1, "tauri-apps", "tauri").await;

    let collection_id = upsert_collection_draft(
        &db,
        draft(
            "Rust Desktop Apps",
            "Tools for building desktop apps in Rust",
            serde_json::json!({
                "why_this_collection_exists": "These projects help build desktop software.",
                "core_repositories": ["tauri"]
            }),
            vec![CollectionItemDraft {
                repository_id: repo_id,
                reason: "Core desktop framework".to_string(),
            }],
        ),
    )
    .await
    .unwrap();

    let collection = db.get_collection(collection_id).await.unwrap().unwrap();
    assert_eq!(collection.title, "Rust Desktop Apps");
    assert_eq!(
        collection.summary_json,
        serde_json::json!({
            "why_this_collection_exists": "These projects help build desktop software.",
            "core_repositories": ["tauri"]
        })
    );

    let items = db.collection_items(collection_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].repository_id, repo_id);
}

#[tokio::test]
async fn upserting_same_title_replaces_summary_and_item_set() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let tauri_repo_id = seed_repository(&db, account_id, 1, "tauri-apps", "tauri").await;
    let wry_repo_id = seed_repository(&db, account_id, 2, "tauri-apps", "wry").await;

    let collection_id = upsert_collection_draft(
        &db,
        draft(
            "Rust Desktop Apps",
            "First pass",
            serde_json::json!({ "core_repositories": ["tauri"] }),
            vec![CollectionItemDraft {
                repository_id: tauri_repo_id,
                reason: "Original framework pick".to_string(),
            }],
        ),
    )
    .await
    .unwrap();

    let updated_collection_id = upsert_collection_draft(
        &db,
        draft(
            "Rust Desktop Apps",
            "Updated pass",
            serde_json::json!({ "core_repositories": ["wry"] }),
            vec![CollectionItemDraft {
                repository_id: wry_repo_id,
                reason: "Updated focus".to_string(),
            }],
        ),
    )
    .await
    .unwrap();

    assert_eq!(collection_id, updated_collection_id);

    let collection = db.get_collection(collection_id).await.unwrap().unwrap();
    assert_eq!(collection.description, "Updated pass");
    assert_eq!(
        collection.summary_json,
        serde_json::json!({ "core_repositories": ["wry"] })
    );

    let items = db.collection_items(collection_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].repository_id, wry_repo_id);
    assert_eq!(items[0].reason, "Updated focus");
}

#[tokio::test]
async fn upserting_same_title_with_no_items_clears_prior_items() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = seed_repository(&db, account_id, 1, "tauri-apps", "tauri").await;

    let collection_id = upsert_collection_draft(
        &db,
        draft(
            "Rust Desktop Apps",
            "Has one item",
            serde_json::json!({ "core_repositories": ["tauri"] }),
            vec![CollectionItemDraft {
                repository_id: repo_id,
                reason: "Original item".to_string(),
            }],
        ),
    )
    .await
    .unwrap();

    upsert_collection_draft(
        &db,
        draft(
            "Rust Desktop Apps",
            "No longer pinned",
            serde_json::json!({ "core_repositories": [] }),
            vec![],
        ),
    )
    .await
    .unwrap();

    let items = db.collection_items(collection_id).await.unwrap();
    assert!(items.is_empty());
}

#[tokio::test]
async fn duplicate_repository_id_in_draft_returns_error() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = seed_repository(&db, account_id, 1, "tauri-apps", "tauri").await;

    let err = upsert_collection_draft(
        &db,
        draft(
            "Rust Desktop Apps",
            "Duplicate items",
            serde_json::json!({ "core_repositories": ["tauri"] }),
            vec![
                CollectionItemDraft {
                    repository_id: repo_id,
                    reason: "First reason".to_string(),
                },
                CollectionItemDraft {
                    repository_id: repo_id,
                    reason: "Second reason".to_string(),
                },
            ],
        ),
    )
    .await
    .unwrap_err();

    assert!(err
        .to_string()
        .contains("duplicate repository_id 1 in collection draft 'Rust Desktop Apps'"));
}

#[tokio::test]
async fn item_write_failure_rolls_back_whole_draft_update() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = seed_repository(&db, account_id, 1, "tauri-apps", "tauri").await;

    sqlx::query("DROP TABLE collection_items")
        .execute(db.pool())
        .await
        .unwrap();

    let err = upsert_collection_draft(
        &db,
        draft(
            "Rust Desktop Apps",
            "Should not persist",
            serde_json::json!({ "core_repositories": ["tauri"] }),
            vec![CollectionItemDraft {
                repository_id: repo_id,
                reason: "This insert will fail".to_string(),
            }],
        ),
    )
    .await
    .unwrap_err();

    assert!(err.to_string().contains("collection_items"));

    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM collections WHERE title = ?1")
        .bind("Rust Desktop Apps")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(count, 0);
}
