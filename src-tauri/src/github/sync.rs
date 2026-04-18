use std::collections::HashSet;

use serde_json::json;

use crate::{
    domain::TaskKind,
    error::{AppError, AppResult},
    storage::{
        repositories::{
            mark_account_repositories_unstarred_with_connection, upsert_repository_with_connection,
        },
        Db, NewTask, RepositoryInput,
    },
};

use super::GitHubClient;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyncStarsResult {
    pub pages_fetched: u32,
    pub starred_seen: u64,
    pub repositories_upserted: u64,
    pub repositories_unstarred: u64,
    pub analysis_tasks_enqueued: u64,
}

pub async fn sync_starred_repositories(db: &Db, client: &GitHubClient) -> AppResult<SyncStarsResult> {
    let user = client.fetch_current_user().await?;
    let account_id = db.upsert_account(&user.login, client.token()).await?;
    let previously_starred = db.active_starred_github_ids(account_id).await?;

    let mut tx = db
        .pool()
        .begin()
        .await
        .map_err(|err| AppError::Storage(format!("begin GitHub sync transaction: {err}")))?;

    mark_account_repositories_unstarred_with_connection(&mut *tx, account_id).await?;

    let mut pages_fetched = 0_u32;
    let mut starred_seen = 0_u64;
    let mut repositories_upserted = 0_u64;
    let mut seen_github_ids = HashSet::new();
    let mut synced_repository_ids = Vec::new();
    let mut page = 1_u32;

    loop {
        let repositories = client.fetch_starred_page(page).await?;
        pages_fetched += 1;

        if repositories.is_empty() {
            break;
        }

        for starred_repository in repositories {
            let repository = starred_repository.repo;
            starred_seen += 1;
            seen_github_ids.insert(repository.id);
            let repository_id = upsert_repository_with_connection(
                &mut *tx,
                &RepositoryInput {
                    account_id,
                    github_id: repository.id,
                    owner: repository.owner.login,
                    name: repository.name,
                    description: repository.description,
                    primary_language: repository.language,
                    stars: repository.stargazers_count,
                    forks: repository.forks_count,
                    html_url: repository.html_url,
                    is_starred: true,
                },
            )
            .await?;
            synced_repository_ids.push(repository_id);
            repositories_upserted += 1;
        }

        page += 1;
    }

    tx.commit()
        .await
        .map_err(|err| AppError::Storage(format!("commit GitHub sync transaction: {err}")))?;

    let repositories_unstarred = previously_starred
        .difference(&seen_github_ids)
        .count() as u64;

    let mut analysis_tasks_enqueued = 0_u64;
    let mut queued_repository_ids = HashSet::new();

    for repository_id in synced_repository_ids {
        if !queued_repository_ids.insert(repository_id) {
            continue;
        }

        if db.get_repo_analysis(repository_id).await?.is_some() {
            continue;
        }

        if db
            .has_active_repository_task(TaskKind::AnalyzeRepo, repository_id)
            .await?
        {
            continue;
        }

        db.enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await?;
        analysis_tasks_enqueued += 1;
    }

    Ok(SyncStarsResult {
        pages_fetched,
        starred_seen,
        repositories_upserted,
        repositories_unstarred,
        analysis_tasks_enqueued,
    })
}
