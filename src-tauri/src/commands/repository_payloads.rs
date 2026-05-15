use crate::{
    app_state::AppState,
    domain::Repository,
    error::{AppError, AppResult},
    storage::{
        repositories::{RepoAnalysisRow, RepositoryBrowseRow},
        Db,
    },
    tasks::repository_analysis_job::{
        ensure_repository_analysis_job_item, has_unfinished_repository_analysis_job_item,
    },
};

use super::{
    load_dashboard_payload, load_dashboard_payload_for_state,
    state_access::{
        account_db_required, current_account_required, current_account_required_from_controller,
        mounted_account,
    },
    AnalyzeRepositoryPayload, RepositoryDetailPayload, RepositoryListInput,
    RepositoryListItemPayload, RepositoryListPayload,
};

impl From<RepositoryBrowseRow> for RepositoryListItemPayload {
    fn from(row: RepositoryBrowseRow) -> Self {
        Self {
            id: row.id,
            full_name: row.full_name,
            description: row.description,
            primary_language: row.primary_language,
            topics: row.topics,
            starred_at: row.starred_at,
            pushed_at: row.pushed_at,
            archived: row.archived,
            analysis_status: row.analysis_status,
            quality_score: row.quality_score,
            risk_level: row.risk_level,
            ai_summary_snippet: row.ai_summary_snippet,
        }
    }
}

pub(super) fn repository_detail_payload(
    repository: Repository,
    analysis: Option<RepoAnalysisRow>,
) -> RepositoryDetailPayload {
    RepositoryDetailPayload {
        id: repository.id,
        github_id: repository.github_id,
        name: repository.name,
        full_name: repository.full_name,
        owner_login: repository.owner_login,
        description: repository.description,
        topics: repository.topics,
        primary_language: repository.language,
        license: repository.license,
        visibility: repository.visibility,
        archived: repository.archived.unwrap_or(false),
        disabled: repository.disabled.unwrap_or(false),
        is_fork: repository.is_fork.unwrap_or(false),
        default_branch: repository.default_branch,
        homepage: repository.homepage,
        html_url: repository.html_url,
        stars: repository.stargazers_count,
        watchers: repository.watchers_count,
        forks: repository.forks_count,
        open_issues_count: repository.open_issues_count.unwrap_or(0),
        size: repository.size,
        starred_at: repository.starred_at,
        created_at: repository.created_at,
        updated_at: repository.updated_at,
        pushed_at: repository.pushed_at,
        has_issues: repository.has_issues.unwrap_or(false),
        has_discussions: repository.has_discussions.unwrap_or(false),
        has_wiki: repository.has_wiki.unwrap_or(false),
        has_pages: repository.has_pages.unwrap_or(false),
        analysis_status: if analysis.is_some() {
            "ready".to_string()
        } else {
            "pending".to_string()
        },
        ai_summary: analysis.as_ref().map(|analysis| analysis.summary.clone()),
        analysis_updated_at_ts: analysis.as_ref().map(|analysis| analysis.updated_at_ts),
        quality_score: analysis.as_ref().map(|analysis| analysis.quality_score),
        activity_score: analysis.as_ref().map(|analysis| analysis.activity_score),
        risk_level: analysis.map(|analysis| analysis.risk_level),
    }
}

pub(super) async fn list_repositories_payload_for_state(
    state: &AppState,
    input: RepositoryListInput,
) -> AppResult<RepositoryListPayload> {
    let Some(account_db) = mounted_account(state).map(|account| account.db.clone()) else {
        return Ok(RepositoryListPayload {
            total: 0,
            repositories: vec![],
        });
    };
    let Some(account) = state.controller_db.current_account().await? else {
        return Ok(RepositoryListPayload {
            total: 0,
            repositories: vec![],
        });
    };
    let repositories = account_db
        .list_repositories(account.id, &input)
        .await?
        .into_iter()
        .map(RepositoryListItemPayload::from)
        .collect::<Vec<_>>();

    Ok(RepositoryListPayload {
        total: repositories.len() as i64,
        repositories,
    })
}

pub(super) async fn get_repository_detail_payload_for_state(
    state: &AppState,
    repository_id: i64,
) -> AppResult<RepositoryDetailPayload> {
    let account = current_account_required_from_controller(state).await?;
    let repository_db = account_db_required(state)?;
    let repository = repository_db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let analysis = repository_db.get_repo_analysis(repository_id).await?;

    Ok(repository_detail_payload(repository, analysis))
}

pub(super) async fn analyze_repository_payload_for_state(
    state: &AppState,
    repository_id: i64,
) -> AppResult<AnalyzeRepositoryPayload> {
    let account = current_account_required_from_controller(state).await?;
    let repository_db = account_db_required(state)?;
    let repository = repository_db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let already_queued =
        has_unfinished_repository_analysis_job_item(&repository_db, account.id, repository.id)
            .await?;

    let message = if already_queued {
        "Repository analysis already queued."
    } else {
        ensure_repository_analysis_job_item(&repository_db, account.id, repository.id).await?;
        state.notify_task_workers();
        "Repository analysis queued."
    };

    Ok(AnalyzeRepositoryPayload {
        analyzed: false,
        repository_id: Some(repository.id),
        repository_full_name: Some(repository.full_name),
        summary: None,
        quality_score: None,
        risk_level: None,
        dashboard: load_dashboard_payload_for_state(state).await?,
        message: message.to_string(),
    })
}

pub async fn list_repositories_payload(
    db: &Db,
    input: RepositoryListInput,
) -> AppResult<RepositoryListPayload> {
    let Some(account) = db.current_account().await? else {
        return Ok(RepositoryListPayload {
            total: 0,
            repositories: vec![],
        });
    };
    let repositories = db
        .list_repositories(account.id, &input)
        .await?
        .into_iter()
        .map(RepositoryListItemPayload::from)
        .collect::<Vec<_>>();

    Ok(RepositoryListPayload {
        total: repositories.len() as i64,
        repositories,
    })
}

pub async fn get_repository_detail_payload(
    db: &Db,
    repository_id: i64,
) -> AppResult<RepositoryDetailPayload> {
    let account = current_account_required(db).await?;
    let repository = db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let analysis = db.get_repo_analysis(repository_id).await?;

    Ok(repository_detail_payload(repository, analysis))
}

pub async fn analyze_repository_payload(
    db: &Db,
    repository_id: i64,
) -> AppResult<AnalyzeRepositoryPayload> {
    let account = current_account_required(db).await?;
    let repository = db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let already_queued =
        has_unfinished_repository_analysis_job_item(db, repository.account_id, repository.id)
            .await?;

    let message = if already_queued {
        "Repository analysis already queued."
    } else {
        ensure_repository_analysis_job_item(db, repository.account_id, repository.id).await?;
        "Repository analysis queued."
    };

    Ok(AnalyzeRepositoryPayload {
        analyzed: false,
        repository_id: Some(repository.id),
        repository_full_name: Some(repository.full_name),
        summary: None,
        quality_score: None,
        risk_level: None,
        dashboard: load_dashboard_payload(db).await?,
        message: message.to_string(),
    })
}
