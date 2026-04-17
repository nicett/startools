use startools_lib::analysis::{upsert_collection_draft, CollectionDraft, CollectionItemDraft};
use startools_lib::storage::{Db, RepositoryInput};

#[tokio::test]
async fn collection_draft_persists_summary_and_items() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = db
        .upsert_repository(RepositoryInput {
            account_id,
            github_id: 1,
            owner: "tauri-apps".to_string(),
            name: "tauri".to_string(),
            description: None,
            primary_language: Some("Rust".to_string()),
            stars: 1,
            forks: 1,
            html_url: "https://github.com/tauri-apps/tauri".to_string(),
        })
        .await
        .unwrap();

    let collection_id = upsert_collection_draft(
        &db,
        CollectionDraft {
            title: "Rust Desktop Apps".to_string(),
            description: "Tools for building desktop apps in Rust".to_string(),
            summary_json: serde_json::json!({
                "why_this_collection_exists": "These projects help build desktop software.",
                "core_repositories": ["tauri"]
            }),
            items: vec![CollectionItemDraft {
                repository_id: repo_id,
                reason: "Core desktop framework".to_string(),
            }],
        },
    )
    .await
    .unwrap();

    let collection = db.get_collection(collection_id).await.unwrap().unwrap();
    assert_eq!(collection.title, "Rust Desktop Apps");
    let items = db.collection_items(collection_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].repository_id, repo_id);
}
