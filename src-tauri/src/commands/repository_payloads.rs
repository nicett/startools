use crate::{
    domain::Repository,
    storage::repositories::{RepoAnalysisRow, RepositoryBrowseRow},
};

use super::{RepositoryDetailPayload, RepositoryListItemPayload};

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
