use crate::error::AppResult;
use crate::storage::Db;

#[derive(Debug, Clone)]
pub struct CollectionItemDraft {
    pub repository_id: i64,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct CollectionDraft {
    pub title: String,
    pub description: String,
    pub summary_json: serde_json::Value,
    pub items: Vec<CollectionItemDraft>,
}

pub async fn upsert_collection_draft(db: &Db, draft: CollectionDraft) -> AppResult<i64> {
    let items = draft
        .items
        .into_iter()
        .map(|item| (item.repository_id, item.reason))
        .collect::<Vec<_>>();

    db.save_collection_draft(&draft.title, &draft.description, draft.summary_json, &items)
        .await
}
