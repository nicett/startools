use std::collections::{BTreeSet, HashSet};

use serde_json::json;

use crate::{
    domain::TaskKind,
    error::{AppError, AppResult},
    storage::{
        repositories::{
            mark_account_repositories_unstarred_with_connection, upsert_repository_with_connection,
            RepositorySyncSnapshot,
        },
        Db, NewTask, RepositoryInput,
    },
    tasks::repository_analysis_job::ensure_repository_analysis_job_item,
};

use super::GitHubClient;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyncStarsResult {
    pub pages_fetched: u32,
    pub starred_seen: u64,
    pub repositories_upserted: u64,
    pub repositories_unstarred: u64,
    pub repositories_added: u64,
    pub repositories_metadata_updated: u64,
    pub analysis_tasks_enqueued: u64,
}

pub async fn sync_starred_repositories(
    db: &Db,
    client: &GitHubClient,
) -> AppResult<SyncStarsResult> {
    sync_starred_repositories_with_controller(db, db, client).await
}

pub async fn sync_starred_repositories_with_controller(
    account_db: &Db,
    controller_db: &Db,
    client: &GitHubClient,
) -> AppResult<SyncStarsResult> {
    let user = client.fetch_current_user().await?;
    let adopt_account_id = controller_db
        .current_account()
        .await?
        .filter(|account| account.github_user_id == 0)
        .map(|account| account.id);
    let account_id = controller_db
        .upsert_account_identity_with_adoption(
            user.id,
            &user.login,
            client.token(),
            adopt_account_id,
        )
        .await?;
    let previous_snapshots = account_db
        .active_repository_sync_snapshots(account_id)
        .await?;
    let previously_starred = previous_snapshots.keys().copied().collect::<HashSet<_>>();

    let mut tx = account_db
        .pool()
        .begin()
        .await
        .map_err(|err| AppError::Storage(format!("begin GitHub sync transaction: {err}")))?;

    mark_account_repositories_unstarred_with_connection(&mut *tx, account_id).await?;

    let mut pages_fetched = 0_u32;
    let mut starred_seen = 0_u64;
    let mut repositories_upserted = 0_u64;
    let mut repositories_added = 0_u64;
    let mut repositories_metadata_updated = 0_u64;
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
            let was_known = previous_snapshots.get(&repository.id);
            if was_known.is_none() {
                repositories_added += 1;
            } else if repository_metadata_changed(
                was_known.unwrap(),
                &repository,
                &starred_repository.starred_at,
                &repository.topics,
            ) {
                repositories_metadata_updated += 1;
            }
            let repository_id = upsert_repository_with_connection(
                &mut *tx,
                &RepositoryInput {
                    account_id,
                    github_id: repository.id,
                    name: repository.name,
                    full_name: repository.full_name,
                    owner_login: repository.owner.login,
                    owner_type: repository.owner.owner_type,
                    description: repository.description,
                    topics: repository.topics,
                    language: repository.language,
                    license: repository.license.map(|license| license.spdx_id),
                    visibility: repository.visibility,
                    archived: repository.archived,
                    disabled: repository.disabled,
                    is_fork: repository.fork,
                    default_branch: repository.default_branch,
                    homepage: repository.homepage,
                    stargazers_count: repository.stargazers_count,
                    watchers_count: repository.watchers_count,
                    forks_count: repository.forks_count,
                    open_issues_count: repository.open_issues_count,
                    size: repository.size,
                    starred_at: Some(starred_repository.starred_at),
                    created_at: Some(repository.created_at),
                    updated_at: Some(repository.updated_at),
                    pushed_at: repository.pushed_at,
                    has_issues: repository.has_issues,
                    has_discussions: repository.has_discussions,
                    has_wiki: repository.has_wiki,
                    has_pages: repository.has_pages,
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
    controller_db.mark_account_synced(account_id).await?;

    let repositories_unstarred = previously_starred.difference(&seen_github_ids).count() as u64;

    let mut analysis_tasks_enqueued = 0_u64;
    let mut queued_repository_ids = HashSet::new();

    for repository_id in synced_repository_ids {
        if !queued_repository_ids.insert(repository_id) {
            continue;
        }

        if account_db.get_repo_analysis(repository_id).await?.is_some() {
            continue;
        }

        if account_db
            .has_active_repository_task(TaskKind::AnalyzeRepo, repository_id)
            .await?
        {
            ensure_repository_analysis_job_item(account_db, account_id, repository_id).await?;
            continue;
        }

        account_db
            .enqueue_task(NewTask {
                kind: TaskKind::AnalyzeRepo,
                payload: json!({ "repository_id": repository_id }),
            })
            .await?;
        ensure_repository_analysis_job_item(account_db, account_id, repository_id).await?;
        analysis_tasks_enqueued += 1;
    }

    Ok(SyncStarsResult {
        pages_fetched,
        starred_seen,
        repositories_upserted,
        repositories_unstarred,
        repositories_added,
        repositories_metadata_updated,
        analysis_tasks_enqueued,
    })
}

fn repository_metadata_changed(
    previous: &RepositorySyncSnapshot,
    current: &super::GitHubRepository,
    starred_at: &str,
    topics: &[String],
) -> bool {
    previous.owner_login.as_str() != current.owner.login.as_str()
        || previous.owner_type.as_deref() != current.owner.owner_type.as_deref()
        || previous.name.as_str() != current.name.as_str()
        || previous.full_name.as_str() != current.full_name.as_str()
        || previous.description.as_deref() != current.description.as_deref()
        || previous.primary_language.as_deref() != current.language.as_deref()
        || previous.language.as_deref() != current.language.as_deref()
        || previous.license.as_deref()
            != current
                .license
                .as_ref()
                .map(|license| license.spdx_id.as_str())
        || previous.visibility.as_deref() != current.visibility.as_deref()
        || previous.starred_at.as_deref() != Some(starred_at)
        || previous.created_at.as_deref() != Some(current.created_at.as_str())
        || previous.updated_at.as_deref() != Some(current.updated_at.as_str())
        || previous.pushed_at.as_deref() != current.pushed_at.as_deref()
        || previous.homepage.as_deref() != current.homepage.as_deref()
        || previous.stargazers_count != current.stargazers_count
        || previous.watchers_count != current.watchers_count
        || previous.forks_count != current.forks_count
        || previous.open_issues_count != current.open_issues_count
        || previous.size != current.size
        || previous.archived != current.archived
        || previous.disabled != current.disabled
        || previous.is_fork != current.fork
        || previous.default_branch.as_deref() != current.default_branch.as_deref()
        || previous.has_issues != current.has_issues
        || previous.has_discussions != current.has_discussions
        || previous.has_wiki != current.has_wiki
        || previous.has_pages != current.has_pages
        || previous.html_url.as_str() != current.html_url.as_str()
        || normalized_topic_set(&previous.topics) != normalized_topic_set(topics)
}

fn normalized_topic_set(topics: &[String]) -> BTreeSet<String> {
    topics
        .iter()
        .map(|topic| topic.trim().to_ascii_lowercase())
        .filter(|topic| !topic.is_empty())
        .collect()
}
