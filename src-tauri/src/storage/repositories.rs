use crate::{
    ai::RepoAnalysisOutput,
    domain::Repository,
    error::{AppError, AppResult},
};

use std::collections::HashSet;

use super::{usage::insert_usage_with_connection, Db, UsageInput};

#[derive(Debug, Clone, PartialEq)]
pub struct RepositoryInput {
    pub account_id: i64,
    pub github_id: i64,
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub html_url: String,
    pub is_starred: bool,
}

#[derive(Debug, Clone)]
pub struct RepoAnalysisRow {
    pub repository_id: i64,
    pub summary: String,
    pub quality_score: i64,
    pub activity_score: i64,
    pub risk_level: String,
    pub analysis_json: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollectionRow {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub summary_json: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollectionItemRow {
    pub id: i64,
    pub collection_id: i64,
    pub repository_id: i64,
    pub reason: String,
}

impl Db {
    pub async fn upsert_account(&self, github_login: &str, github_token: &str) -> AppResult<i64> {
        sqlx::query(
            r#"INSERT INTO accounts (github_login, github_token)
            VALUES (?1, ?2)
            ON CONFLICT(github_login) DO UPDATE SET
                github_token = excluded.github_token,
                updated_at = CURRENT_TIMESTAMP"#,
        )
        .bind(github_login)
        .bind(github_token)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        let (id,) = sqlx::query_as::<_, (i64,)>("SELECT id FROM accounts WHERE github_login = ?1")
            .bind(github_login)
            .fetch_one(self.pool())
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;

        Ok(id)
    }

    pub async fn upsert_repository(&self, input: RepositoryInput) -> AppResult<i64> {
        let mut conn = self
            .pool()
            .acquire()
            .await
            .map_err(|err| AppError::Storage(format!("acquire repository connection: {err}")))?;
        upsert_repository_with_connection(&mut *conn, &input).await
    }

    pub async fn active_starred_github_ids(&self, account_id: i64) -> AppResult<HashSet<i64>> {
        let rows = sqlx::query_as::<_, (i64,)>(
            r#"SELECT github_id
            FROM repositories
            WHERE account_id = ?1 AND is_starred = 1"#,
        )
        .bind(account_id)
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!(
            "list active starred repository ids for account {account_id}: {err}"
        )))?;

        Ok(rows.into_iter().map(|(github_id,)| github_id).collect())
    }

    pub async fn get_repository(&self, id: i64) -> AppResult<Option<Repository>> {
        let row = sqlx::query_as::<
            _,
            (
                i64,
                i64,
                i64,
                String,
                String,
                Option<String>,
                Option<String>,
                i64,
                i64,
                String,
                bool,
            ),
        >(
            r#"SELECT id, account_id, github_id, owner, name, description, primary_language, stars, forks, html_url, is_starred
            FROM repositories
            WHERE id = ?1"#,
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        let Some(
            (
                id,
                account_id,
                github_id,
                owner,
                name,
                description,
                primary_language,
                stars,
                forks,
                html_url,
                is_starred,
            ),
        ) = row else {
            return Ok(None);
        };

        Ok(Some(Repository {
            id,
            account_id,
            github_id,
            owner,
            name,
            description,
            primary_language,
            stars,
            forks,
            html_url,
            is_starred,
        }))
    }

    pub async fn first_unanalyzed_starred_repository(&self) -> AppResult<Option<Repository>> {
        let row = sqlx::query_as::<
            _,
            (
                i64,
                i64,
                i64,
                String,
                String,
                Option<String>,
                Option<String>,
                i64,
                i64,
                String,
                bool,
            ),
        >(
            r#"SELECT r.id, r.account_id, r.github_id, r.owner, r.name, r.description,
                r.primary_language, r.stars, r.forks, r.html_url, r.is_starred
            FROM repositories r
            LEFT JOIN repo_analyses a ON a.repository_id = r.id
            WHERE r.is_starred = 1 AND a.repository_id IS NULL
            ORDER BY r.id ASC
            LIMIT 1"#,
        )
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!("select first unanalyzed starred repository: {err}"))
        })?;

        Ok(row.map(
            |(
                id,
                account_id,
                github_id,
                owner,
                name,
                description,
                primary_language,
                stars,
                forks,
                html_url,
                is_starred,
            )| Repository {
                id,
                account_id,
                github_id,
                owner,
                name,
                description,
                primary_language,
                stars,
                forks,
                html_url,
                is_starred,
            },
        ))
    }

    pub async fn upsert_repo_analysis(
        &self,
        repository_id: i64,
        output: &RepoAnalysisOutput,
    ) -> AppResult<()> {
        upsert_repo_analysis_with_connection(self.pool(), repository_id, output).await
    }

    pub async fn save_repo_analysis_result(
        &self,
        repository_id: i64,
        output: &RepoAnalysisOutput,
        usage: Option<UsageInput>,
    ) -> AppResult<()> {
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|err| AppError::Storage(format!(
                "begin save repo analysis transaction for repository {repository_id}: {err}"
            )))?;

        upsert_repo_analysis_with_connection(&mut *tx, repository_id, output).await?;

        if let Some(usage) = usage {
            insert_usage_with_connection(&mut *tx, usage).await.map_err(|err| match err {
                AppError::Storage(message) => AppError::Storage(format!(
                    "insert usage while saving repo analysis for repository {repository_id}: {message}"
                )),
                other => other,
            })?;
        }

        tx.commit().await.map_err(|err| {
            AppError::Storage(format!(
                "commit save repo analysis transaction for repository {repository_id}: {err}"
            ))
        })?;

        Ok(())
    }

    pub async fn get_repo_analysis(&self, repository_id: i64) -> AppResult<Option<RepoAnalysisRow>> {
        let row = sqlx::query_as::<_, (i64, String, i64, i64, String, String)>(
            r#"SELECT repository_id, summary, quality_score, activity_score, risk_level, analysis_json
            FROM repo_analyses
            WHERE repository_id = ?1"#,
        )
        .bind(repository_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!("get repo analysis for repository {repository_id}: {err}"))
        })?;

        let Some((repository_id, summary, quality_score, activity_score, risk_level, analysis_json)) = row else {
            return Ok(None);
        };

        let parsed: RepoAnalysisOutput =
            serde_json::from_str(&analysis_json).map_err(|err| {
                AppError::Storage(format!(
                    "get repo analysis JSON for repository {repository_id}: {err}"
                ))
            })?;
        let analysis_json = serde_json::to_value(parsed).map_err(|err| {
            AppError::Storage(format!(
                "get repo analysis JSON for repository {repository_id}: {err}"
            ))
        })?;

        Ok(Some(RepoAnalysisRow {
            repository_id,
            summary,
            quality_score,
            activity_score,
            risk_level,
            analysis_json,
        }))
    }

    pub async fn save_collection_draft(
        &self,
        title: &str,
        description: &str,
        summary_json: serde_json::Value,
        items: &[(i64, String)],
    ) -> AppResult<i64> {
        validate_collection_items(title, items)?;

        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!(
                "begin save collection draft transaction for '{title}': {err}"
            ))
        })?;

        let collection_id =
            upsert_collection_with_connection(&mut *tx, title, description, summary_json).await?;
        replace_collection_items_with_connection(&mut *tx, collection_id, items).await?;

        tx.commit().await.map_err(|err| {
            AppError::Storage(format!(
                "commit save collection draft transaction for '{title}': {err}"
            ))
        })?;

        Ok(collection_id)
    }

    pub async fn get_collection(&self, collection_id: i64) -> AppResult<Option<CollectionRow>> {
        let row = sqlx::query_as::<_, (i64, String, String, String)>(
            r#"SELECT id, title, description, summary_json
            FROM collections
            WHERE id = ?1"#,
        )
        .bind(collection_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!("get collection {collection_id}: {err}"))
        })?;

        let Some((id, title, description, summary_json_text)) = row else {
            return Ok(None);
        };

        let summary_json = serde_json::from_str(&summary_json_text).map_err(|err| {
            AppError::Storage(format!(
                "parse collection summary JSON for collection {collection_id}: {err}"
            ))
        })?;

        Ok(Some(CollectionRow {
            id,
            title,
            description,
            summary_json,
        }))
    }

    pub async fn collection_items(
        &self,
        collection_id: i64,
    ) -> AppResult<Vec<CollectionItemRow>> {
        let rows = sqlx::query_as::<_, (i64, i64, i64, String)>(
            r#"SELECT id, collection_id, repository_id, reason
            FROM collection_items
            WHERE collection_id = ?1
            ORDER BY repository_id ASC, id ASC"#,
        )
        .bind(collection_id)
        .fetch_all(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "list collection items for collection {collection_id}: {err}"
            ))
        })?;

        Ok(rows
            .into_iter()
            .map(|(id, collection_id, repository_id, reason)| CollectionItemRow {
                id,
                collection_id,
                repository_id,
                reason,
            })
            .collect())
    }
}

async fn upsert_repo_analysis_with_connection(
    conn: impl sqlx::Executor<'_, Database = sqlx::Sqlite>,
    repository_id: i64,
    output: &RepoAnalysisOutput,
) -> AppResult<()> {
    let analysis_json = serde_json::to_string(output).map_err(|err| {
        AppError::Storage(format!(
            "serialize repo analysis JSON for repository {repository_id}: {err}"
        ))
    })?;

    sqlx::query(
        r#"INSERT INTO repo_analyses (
            repository_id, summary, analysis_json, quality_score, activity_score, risk_level
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT(repository_id) DO UPDATE SET
            summary = excluded.summary,
            analysis_json = excluded.analysis_json,
            quality_score = excluded.quality_score,
            activity_score = excluded.activity_score,
            risk_level = excluded.risk_level,
            updated_at = CURRENT_TIMESTAMP"#,
    )
    .bind(repository_id)
    .bind(&output.summary)
    .bind(analysis_json)
    .bind(output.quality_score)
    .bind(output.activity_score)
    .bind(&output.risk_level)
    .execute(conn)
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "upsert repo analysis for repository {repository_id}: {err}"
        ))
    })?;

    Ok(())
}

pub(crate) async fn upsert_repository_with_connection(
    conn: &mut sqlx::SqliteConnection,
    input: &RepositoryInput,
) -> AppResult<i64> {
    sqlx::query(
        r#"INSERT INTO repositories (
            account_id, github_id, owner, name, description, primary_language, stars, forks, html_url, is_starred
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(account_id, github_id) DO UPDATE SET
            owner = excluded.owner,
            name = excluded.name,
            description = excluded.description,
            primary_language = excluded.primary_language,
            stars = excluded.stars,
            forks = excluded.forks,
            html_url = excluded.html_url,
            is_starred = excluded.is_starred,
            synced_at = CURRENT_TIMESTAMP"#,
    )
    .bind(input.account_id)
    .bind(input.github_id)
    .bind(&input.owner)
    .bind(&input.name)
    .bind(&input.description)
    .bind(&input.primary_language)
    .bind(input.stars)
    .bind(input.forks)
    .bind(&input.html_url)
    .bind(input.is_starred)
    .execute(&mut *conn)
    .await
    .map_err(|err| AppError::Storage(format!(
        "upsert repository {} for account {}: {err}",
        input.github_id, input.account_id
    )))?;

    let (id,) = sqlx::query_as::<_, (i64,)>(
        "SELECT id FROM repositories WHERE account_id = ?1 AND github_id = ?2",
    )
    .bind(input.account_id)
    .bind(input.github_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(|err| AppError::Storage(format!(
        "get repository id {} for account {}: {err}",
        input.github_id, input.account_id
    )))?;

    Ok(id)
}

pub(crate) async fn mark_account_repositories_unstarred_with_connection(
    conn: &mut sqlx::SqliteConnection,
    account_id: i64,
) -> AppResult<u64> {
    let result = sqlx::query(
        r#"UPDATE repositories
        SET is_starred = 0, synced_at = CURRENT_TIMESTAMP
        WHERE account_id = ?1 AND is_starred = 1"#,
    )
    .bind(account_id)
    .execute(&mut *conn)
    .await
    .map_err(|err| AppError::Storage(format!(
        "mark repositories as unstarred for account {account_id}: {err}"
    )))?;

    Ok(result.rows_affected())
}

fn validate_collection_items(title: &str, items: &[(i64, String)]) -> AppResult<()> {
    let mut seen_repository_ids = HashSet::with_capacity(items.len());

    for (repository_id, _) in items {
        if !seen_repository_ids.insert(*repository_id) {
            return Err(AppError::Storage(format!(
                "duplicate repository_id {repository_id} in collection draft '{title}'"
            )));
        }
    }

    Ok(())
}

async fn upsert_collection_with_connection(
    conn: &mut sqlx::SqliteConnection,
    title: &str,
    description: &str,
    summary_json: serde_json::Value,
) -> AppResult<i64> {
    let summary_json_text = serde_json::to_string(&summary_json).map_err(|err| {
        AppError::Storage(format!(
            "serialize collection summary JSON for title '{title}': {err}"
        ))
    })?;

    sqlx::query(
        r#"INSERT INTO collections (title, description, summary_json)
        VALUES (?1, ?2, ?3)
        ON CONFLICT(title) DO UPDATE SET
            description = excluded.description,
            summary_json = excluded.summary_json,
            updated_at = CURRENT_TIMESTAMP"#,
    )
    .bind(title)
    .bind(description)
    .bind(summary_json_text)
    .execute(&mut *conn)
    .await
    .map_err(|err| AppError::Storage(format!("upsert collection '{title}': {err}")))?;

    let (id,) = sqlx::query_as::<_, (i64,)>("SELECT id FROM collections WHERE title = ?1")
        .bind(title)
        .fetch_one(&mut *conn)
        .await
        .map_err(|err| AppError::Storage(format!("get collection id for '{title}': {err}")))?;

    Ok(id)
}

async fn replace_collection_items_with_connection(
    conn: &mut sqlx::SqliteConnection,
    collection_id: i64,
    items: &[(i64, String)],
) -> AppResult<()> {
    sqlx::query(
        r#"DELETE FROM collection_items
        WHERE collection_id = ?1"#,
    )
    .bind(collection_id)
    .execute(&mut *conn)
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "clear collection items for collection {collection_id}: {err}"
        ))
    })?;

    for (repository_id, reason) in items {
        sqlx::query(
            r#"INSERT INTO collection_items (collection_id, repository_id, reason)
            VALUES (?1, ?2, ?3)"#,
        )
        .bind(collection_id)
        .bind(*repository_id)
        .bind(reason)
        .execute(&mut *conn)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "insert collection item for collection {collection_id} and repository {repository_id}: {err}"
            ))
        })?;
    }

    Ok(())
}
