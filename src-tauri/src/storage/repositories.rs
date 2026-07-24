use crate::{
    ai::RepoAnalysisOutput,
    domain::Repository,
    error::{AppError, AppResult},
};

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fmt,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sqlx::QueryBuilder;

use super::{
    secrets::{account_secret_key, secret_key_for, SecretKind},
    usage::insert_usage_with_connection,
    Db, UsageInput,
};

#[derive(Debug, Clone, PartialEq)]
pub struct RepositoryInput {
    pub account_id: i64,
    pub github_id: i64,
    pub name: String,
    pub full_name: String,
    pub owner_login: String,
    pub owner_type: Option<String>,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub language: Option<String>,
    pub license: Option<String>,
    pub visibility: Option<String>,
    pub archived: Option<bool>,
    pub disabled: Option<bool>,
    pub is_fork: Option<bool>,
    pub default_branch: Option<String>,
    pub homepage: Option<String>,
    pub stargazers_count: i64,
    pub watchers_count: i64,
    pub forks_count: i64,
    pub open_issues_count: Option<i64>,
    pub size: Option<i64>,
    pub starred_at: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub pushed_at: Option<String>,
    pub has_issues: Option<bool>,
    pub has_discussions: Option<bool>,
    pub has_wiki: Option<bool>,
    pub has_pages: Option<bool>,
    pub html_url: String,
    pub is_starred: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRow {
    pub id: i64,
    pub github_user_id: i64,
    pub github_login: String,
    pub last_synced_at_ts: Option<i64>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct GitHubSessionSnapshot {
    pub active_account_id: Option<i64>,
    pub controller_token: Option<String>,
}

impl fmt::Debug for GitHubSessionSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GitHubSessionSnapshot")
            .field("active_account_id", &self.active_account_id)
            .field("controller_token", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStoragePaths {
    pub sqlite_path: PathBuf,
    pub vector_path: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepositoryListInput {
    pub query: Option<String>,
    #[serde(alias = "analysisStatus")]
    pub analysis_status: Option<String>,
    pub languages: Vec<String>,
    pub topics: Vec<String>,
    #[serde(alias = "starredFrom")]
    pub starred_from: Option<String>,
    #[serde(alias = "starredTo")]
    pub starred_to: Option<String>,
    #[serde(alias = "pushedAfter")]
    pub pushed_after: Option<String>,
    pub archived: Option<bool>,
    pub sort: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RepositoryBrowseRow {
    pub id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub topics: Vec<String>,
    pub starred_at: Option<String>,
    pub pushed_at: Option<String>,
    pub archived: bool,
    pub analysis_status: String,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub ai_summary_snippet: Option<String>,
    pub stargazers_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositorySyncSnapshot {
    pub id: i64,
    pub github_id: i64,
    pub owner_login: String,
    pub owner_type: Option<String>,
    pub name: String,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub language: Option<String>,
    pub license: Option<String>,
    pub visibility: Option<String>,
    pub starred_at: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub pushed_at: Option<String>,
    pub homepage: Option<String>,
    pub topics: Vec<String>,
    pub stargazers_count: i64,
    pub watchers_count: i64,
    pub forks_count: i64,
    pub open_issues_count: Option<i64>,
    pub size: Option<i64>,
    pub archived: Option<bool>,
    pub disabled: Option<bool>,
    pub is_fork: Option<bool>,
    pub default_branch: Option<String>,
    pub has_issues: Option<bool>,
    pub has_discussions: Option<bool>,
    pub has_wiki: Option<bool>,
    pub has_pages: Option<bool>,
    pub html_url: String,
}

#[derive(Debug, Clone)]
pub struct RepoAnalysisRow {
    pub repository_id: i64,
    pub summary: String,
    pub quality_score: i64,
    pub activity_score: i64,
    pub risk_level: String,
    pub updated_at_ts: i64,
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

#[derive(Debug, sqlx::FromRow)]
struct RepositoryRow {
    id: i64,
    account_id: i64,
    github_id: i64,
    name: String,
    full_name: String,
    owner_login: String,
    owner_type: Option<String>,
    description: Option<String>,
    language: Option<String>,
    license: Option<String>,
    visibility: Option<String>,
    archived: Option<bool>,
    disabled: Option<bool>,
    is_fork: Option<bool>,
    default_branch: Option<String>,
    homepage: Option<String>,
    stargazers_count: i64,
    watchers_count: i64,
    forks_count: i64,
    open_issues_count: Option<i64>,
    size: Option<i64>,
    starred_at: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    pushed_at: Option<String>,
    has_issues: Option<bool>,
    has_discussions: Option<bool>,
    has_wiki: Option<bool>,
    has_pages: Option<bool>,
    html_url: String,
    is_starred: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct RepositorySyncSnapshotRow {
    id: i64,
    github_id: i64,
    owner_login: String,
    owner_type: Option<String>,
    name: String,
    full_name: String,
    description: Option<String>,
    primary_language: Option<String>,
    language: Option<String>,
    license: Option<String>,
    visibility: Option<String>,
    stargazers_count: i64,
    watchers_count: i64,
    forks_count: i64,
    open_issues_count: Option<i64>,
    size: Option<i64>,
    starred_at: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    pushed_at: Option<String>,
    has_issues: Option<bool>,
    has_discussions: Option<bool>,
    has_wiki: Option<bool>,
    has_pages: Option<bool>,
    html_url: String,
    archived: Option<bool>,
    disabled: Option<bool>,
    is_fork: Option<bool>,
    default_branch: Option<String>,
    homepage: Option<String>,
}

impl Db {
    pub async fn github_session_snapshot(
        &self,
        secret_store: &dyn super::SecretStore,
    ) -> AppResult<GitHubSessionSnapshot> {
        let active_account_id = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT active_account_id FROM app_settings WHERE id = 1",
        )
        .fetch_optional(self.pool())
        .await
        .map_err(|_| AppError::Storage("load GitHub session state failed".to_string()))?
        .flatten();
        let controller_token = secret_store
            .get_secret(&secret_key_for(None, "github_token"))
            .map_err(|_| AppError::Storage("load GitHub session secret failed".to_string()))?;

        Ok(GitHubSessionSnapshot {
            active_account_id,
            controller_token,
        })
    }

    pub async fn activate_github_session(
        &self,
        account_id: i64,
        token: &str,
        secret_store: &dyn super::SecretStore,
    ) -> AppResult<GitHubSessionSnapshot> {
        let snapshot = self.github_session_snapshot(secret_store).await?;
        let key = secret_key_for(None, "github_token");
        if secret_store.set_secret(&key, token).is_err() {
            let restore_failed =
                !restore_github_session_verified(self, &snapshot, secret_store).await;
            return Err(github_session_persistence_error(
                "store GitHub session secret failed",
                false,
                restore_failed,
            ));
        }
        match secret_store.get_secret(&key) {
            Ok(Some(stored_token)) if stored_token == token => {}
            _ => {
                let restore_failed =
                    !restore_github_session_verified(self, &snapshot, secret_store).await;
                return Err(github_session_persistence_error(
                    "GitHub session secret read-back verification failed",
                    false,
                    restore_failed,
                ));
            }
        }

        let mut transaction = match self.pool().begin().await {
            Ok(transaction) => transaction,
            Err(_) => {
                let restore_failed =
                    !restore_github_session_verified(self, &snapshot, secret_store).await;
                return Err(github_session_persistence_error(
                    "begin GitHub session transaction failed",
                    false,
                    restore_failed,
                ));
            }
        };
        let update_result = sqlx::query(
            r#"INSERT INTO app_settings (id, active_account_id)
            VALUES (1, ?1)
            ON CONFLICT(id) DO UPDATE SET active_account_id = excluded.active_account_id"#,
        )
        .bind(account_id)
        .execute(transaction.as_mut())
        .await;
        if update_result.is_err() {
            let rollback_failed = transaction.rollback().await.is_err();
            if rollback_failed {
                reconcile_github_session_after_transaction_error(
                    self,
                    account_id,
                    token,
                    &snapshot,
                    secret_store,
                )
                .await?;
                return Ok(snapshot);
            }
            let restore_failed =
                !restore_github_session_verified(self, &snapshot, secret_store).await;
            return Err(github_session_persistence_error(
                "update active GitHub account failed",
                false,
                restore_failed,
            ));
        }
        if transaction.commit().await.is_err() {
            reconcile_github_session_after_transaction_error(
                self,
                account_id,
                token,
                &snapshot,
                secret_store,
            )
            .await?;
        }
        Ok(snapshot)
    }

    pub async fn restore_github_session(
        &self,
        snapshot: GitHubSessionSnapshot,
        secret_store: &dyn super::SecretStore,
    ) -> AppResult<()> {
        if !restore_github_session_verified(self, &snapshot, secret_store).await {
            return Err(AppError::Storage(
                "restore GitHub session failed".to_string(),
            ));
        }
        Ok(())
    }

    pub async fn clear_github_session(&self) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE app_settings
            SET github_token = NULL,
                active_account_id = NULL
            WHERE id = 1"#,
        )
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("clear GitHub session: {err}")))?;

        Ok(())
    }

    async fn clear_invalid_active_account_reference(
        &self,
        active_account_id: i64,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE app_settings
            SET active_account_id = NULL
            WHERE id = 1 AND active_account_id = ?1"#,
        )
        .bind(active_account_id)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!("clear invalid active account reference: {err}"))
        })?;

        Ok(())
    }

    pub async fn upsert_account(&self, github_login: &str, github_token: &str) -> AppResult<i64> {
        let stable_identity = accounts_use_stable_identity(self.pool()).await?;
        let existing_github_user_id = if stable_identity {
            let existing = sqlx::query_as::<_, (Option<i64>, String)>(
                r#"SELECT github_user_id, github_login
                FROM accounts
                WHERE github_login = ?1"#,
            )
            .bind(github_login)
            .fetch_optional(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("load account identity by login: {err}")))?;

            existing.and_then(|(github_user_id, _)| github_user_id)
        } else {
            None
        };
        self.upsert_account_identity_transactional(
            existing_github_user_id,
            github_login,
            github_token,
            None,
            stable_identity && existing_github_user_id.is_some(),
        )
        .await
    }

    pub async fn upsert_account_identity(
        &self,
        github_user_id: i64,
        github_login: &str,
        github_token: &str,
    ) -> AppResult<i64> {
        self.upsert_account_identity_with_adoption(github_user_id, github_login, github_token, None)
            .await
    }

    pub async fn upsert_account_identity_with_adoption(
        &self,
        github_user_id: i64,
        github_login: &str,
        github_token: &str,
        adopt_account_id: Option<i64>,
    ) -> AppResult<i64> {
        let stable_identity = accounts_use_stable_identity(self.pool()).await?;
        self.upsert_account_identity_transactional(
            Some(github_user_id),
            github_login,
            github_token,
            adopt_account_id,
            stable_identity,
        )
        .await
    }

    async fn upsert_account_identity_transactional(
        &self,
        github_user_id: Option<i64>,
        github_login: &str,
        github_token: &str,
        adopt_account_id: Option<i64>,
        use_stable_identity: bool,
    ) -> AppResult<i64> {
        let mut transaction = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!("begin account identity transaction: {err}"))
        })?;
        let account_id = match (use_stable_identity, github_user_id) {
            (true, Some(github_user_id)) => {
                upsert_account_identity_stable(
                    transaction.as_mut(),
                    github_user_id,
                    github_login,
                    adopt_account_id,
                )
                .await?
            }
            _ => upsert_account_legacy(transaction.as_mut(), github_login).await?,
        };
        let plaintext_clear_result =
            sqlx::query("UPDATE accounts SET github_token = '' WHERE id = ?1")
                .bind(account_id)
                .execute(transaction.as_mut())
                .await;
        if !matches!(plaintext_clear_result, Ok(result) if result.rows_affected() == 1) {
            let rollback_failed = transaction.rollback().await.is_err();
            return Err(account_token_persistence_error(
                "clear legacy account token failed",
                rollback_failed,
                false,
            ));
        }
        let secret_key = account_token_secret_key(account_id);
        let previous_secret = match self.secret_store().get_secret(&secret_key) {
            Ok(previous_secret) => previous_secret,
            Err(_) => {
                let rollback_failed = transaction.rollback().await.is_err();
                return Err(account_token_persistence_error(
                    "load previous account secret failed",
                    rollback_failed,
                    false,
                ));
            }
        };
        if self
            .store_account_github_token(account_id, github_token)
            .is_err()
        {
            let rollback_failed = transaction.rollback().await.is_err();
            let restore_failed = !restore_account_secret_verified(
                self.secret_store().as_ref(),
                &secret_key,
                previous_secret.as_deref(),
            );
            return Err(account_token_persistence_error(
                "store account GitHub token failed",
                rollback_failed,
                restore_failed,
            ));
        }

        let read_back_verified = matches!(
            self.secret_store().get_secret(&secret_key),
            Ok(Some(ref stored_token)) if stored_token == github_token
        );
        if !read_back_verified {
            let rollback_failed = transaction.rollback().await.is_err();
            let restore_failed = !restore_account_secret_verified(
                self.secret_store().as_ref(),
                &secret_key,
                previous_secret.as_deref(),
            );
            return Err(account_token_persistence_error(
                "account token read-back verification failed",
                rollback_failed,
                restore_failed,
            ));
        }

        if transaction.commit().await.is_err() {
            reconcile_account_identity_after_commit_error(
                self,
                account_id,
                github_user_id,
                github_login,
                github_token,
                previous_secret.as_deref(),
                self.secret_store().as_ref(),
            )
            .await?;
        }

        Ok(account_id)
    }

    pub async fn account_by_github_user_id(
        &self,
        github_user_id: i64,
    ) -> AppResult<Option<AccountRow>> {
        if !accounts_use_stable_identity(self.pool()).await? {
            return Ok(None);
        }

        let row = sqlx::query_as::<_, (i64, i64, String, Option<i64>)>(
            r#"SELECT
                id,
                github_user_id,
                github_login,
                COALESCE(last_synced_at_ts, unixepoch(last_synced_at))
            FROM accounts
            WHERE github_user_id = ?1"#,
        )
        .bind(github_user_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load account by GitHub user id: {err}")))?;

        Ok(row.map(
            |(id, github_user_id, github_login, last_synced_at_ts)| AccountRow {
                id,
                github_user_id,
                github_login,
                last_synced_at_ts,
            },
        ))
    }

    pub async fn current_account(&self) -> AppResult<Option<AccountRow>> {
        let Some(active_account_id) = self.active_account_id().await? else {
            return Ok(None);
        };

        if accounts_use_stable_identity(self.pool()).await? {
            let row = sqlx::query_as::<_, (i64, Option<i64>, String, Option<i64>)>(
                r#"SELECT
                    id,
                    github_user_id,
                    github_login,
                    COALESCE(last_synced_at_ts, unixepoch(last_synced_at))
                FROM accounts
                WHERE id = ?1"#,
            )
            .bind(active_account_id)
            .fetch_optional(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("load current GitHub account: {err}")))?;

            return match row {
                Some((id, github_user_id, github_login, last_synced_at_ts)) => {
                    Ok(Some(AccountRow {
                        id,
                        github_user_id: github_user_id.unwrap_or(0),
                        github_login,
                        last_synced_at_ts,
                    }))
                }
                None => {
                    self.clear_invalid_active_account_reference(active_account_id)
                        .await?;
                    Ok(None)
                }
            };
        }

        let row = sqlx::query_as::<_, (i64, String, Option<i64>)>(
            r#"SELECT
                id,
                github_login,
                COALESCE(last_synced_at_ts, unixepoch(last_synced_at))
            FROM accounts
            WHERE id = ?1"#,
        )
        .bind(active_account_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load current GitHub account: {err}")))?;

        match row {
            Some((id, github_login, last_synced_at_ts)) => Ok(Some(AccountRow {
                id,
                github_user_id: 0,
                github_login,
                last_synced_at_ts,
            })),
            None => {
                self.clear_invalid_active_account_reference(active_account_id)
                    .await?;
                Ok(None)
            }
        }
    }

    async fn active_account_id(&self) -> AppResult<Option<i64>> {
        sqlx::query_scalar("SELECT active_account_id FROM app_settings WHERE id = 1")
            .fetch_optional(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("load active account id: {err}")))
    }

    pub async fn delete_account_by_id(&self, account_id: i64) -> AppResult<()> {
        let secret_key = account_token_secret_key(account_id);
        let previous_secret = self.secret_store().get_secret(&secret_key)?;
        self.secret_store().delete_secret(&secret_key)?;
        sqlx::query("DELETE FROM accounts WHERE id = ?1")
            .bind(account_id)
            .execute(self.pool())
            .await
            .map_err(|err| {
                let delete_error = AppError::Storage(format!("delete account {account_id}: {err}"));
                match restore_account_secret(
                    self.secret_store().as_ref(),
                    &secret_key,
                    previous_secret,
                ) {
                    Ok(()) => delete_error,
                    Err(rollback_error) => AppError::Storage(format!(
                        "{delete_error}; restoring account secret also failed: {rollback_error}"
                    )),
                }
            })?;

        Ok(())
    }

    pub async fn purge_account_and_user_profile(
        &self,
        account_id: i64,
        secret_store: &dyn super::SecretStore,
    ) -> AppResult<()> {
        let secret_keys = [
            account_token_secret_key(account_id),
            secret_key_for(None, "github_token"),
            secret_key_for(None, "chat_api_key"),
            secret_key_for(None, "embedding_api_key"),
        ];
        let secret_snapshots = secret_keys
            .iter()
            .map(|key| Ok((key.clone(), secret_store.get_secret(key)?)))
            .collect::<AppResult<Vec<_>>>()?;
        let mut transaction =
            self.pool().begin().await.map_err(|err| {
                AppError::Storage(format!("begin account purge transaction: {err}"))
            })?;
        sqlx::query("DELETE FROM accounts WHERE id = ?1")
            .bind(account_id)
            .execute(transaction.as_mut())
            .await
            .map_err(|err| AppError::Storage(format!("delete account {account_id}: {err}")))?;
        sqlx::query(
            r#"UPDATE app_settings
            SET github_token = NULL,
                active_account_id = NULL,
                chat_provider = NULL,
                chat_base_url = NULL,
                chat_api_key = NULL,
                chat_model = NULL,
                embedding_provider = NULL,
                embedding_base_url = NULL,
                embedding_api_key = NULL,
                embedding_model = NULL,
                active_embedding_provider = NULL,
                active_embedding_model = NULL,
                input_price_per_million = NULL,
                output_price_per_million = NULL
            WHERE id = 1"#,
        )
        .execute(transaction.as_mut())
        .await
        .map_err(|err| AppError::Storage(format!("clear user profile settings: {err}")))?;

        for key in &secret_keys {
            if let Err(error) = secret_store.delete_secret(key) {
                let rollback_error = transaction.rollback().await.err();
                let restore_error =
                    restore_account_secrets_after_error(secret_store, &secret_snapshots, error);
                return match rollback_error {
                    Some(rollback_error) => Err(AppError::Storage(format!(
                        "{restore_error}; rolling back account purge transaction also failed: {rollback_error}"
                    ))),
                    None => Err(restore_error),
                };
            }
        }

        if let Err(error) = transaction.commit().await {
            return Err(restore_account_secrets_after_error(
                secret_store,
                &secret_snapshots,
                AppError::Storage(format!("commit account purge transaction: {error}")),
            ));
        }
        Ok(())
    }

    pub async fn github_token_for_account(&self, account_id: i64) -> AppResult<Option<String>> {
        let row = sqlx::query_as::<_, (String,)>(
            r#"SELECT github_token
            FROM accounts
            WHERE id = ?1"#,
        )
        .bind(account_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!("load GitHub token for account {account_id}: {err}"))
        })?;

        let Some((stored_token,)) = row else {
            return Ok(None);
        };

        if let Some(token) = non_empty_secret(&stored_token) {
            self.store_account_github_token(account_id, token)?;
            self.clear_account_plaintext_github_token(account_id)
                .await?;
            return Ok(Some(token.to_string()));
        }

        self.secret_store()
            .get_secret(&account_token_secret_key(account_id))
    }

    fn store_account_github_token(&self, account_id: i64, github_token: &str) -> AppResult<()> {
        match non_empty_secret(github_token) {
            Some(token) => self
                .secret_store()
                .set_secret(&account_token_secret_key(account_id), token),
            None => self
                .secret_store()
                .delete_secret(&account_token_secret_key(account_id)),
        }
    }

    async fn clear_account_plaintext_github_token(&self, account_id: i64) -> AppResult<()> {
        sqlx::query("UPDATE accounts SET github_token = '' WHERE id = ?1")
            .bind(account_id)
            .execute(self.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!("clear account {account_id} plaintext token: {err}"))
            })?;

        Ok(())
    }

    pub async fn mark_account_synced(&self, account_id: i64) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE accounts
            SET last_synced_at = CURRENT_TIMESTAMP,
                last_synced_at_ts = unixepoch(),
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1"#,
        )
        .bind(account_id)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("mark account {account_id} synced: {err}")))?;

        Ok(())
    }

    pub async fn upsert_repository(&self, input: RepositoryInput) -> AppResult<i64> {
        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!("begin repository upsert transaction: {err}"))
        })?;
        let repository_id = upsert_repository_with_connection(tx.as_mut(), &input).await?;
        tx.commit().await.map_err(|err| {
            AppError::Storage(format!("commit repository upsert transaction: {err}"))
        })?;

        Ok(repository_id)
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
        .map_err(|err| {
            AppError::Storage(format!(
                "list active starred repository ids for account {account_id}: {err}"
            ))
        })?;

        Ok(rows.into_iter().map(|(github_id,)| github_id).collect())
    }

    pub async fn active_repository_sync_snapshots(
        &self,
        account_id: i64,
    ) -> AppResult<HashMap<i64, RepositorySyncSnapshot>> {
        let rows = sqlx::query_as::<_, RepositorySyncSnapshotRow>(
            r#"SELECT id, github_id, owner_login, owner_type, name, full_name, description,
                primary_language, language, license, visibility, stargazers_count, watchers_count,
                forks_count, open_issues_count, size, starred_at, created_at, updated_at, pushed_at,
                has_issues, has_discussions, has_wiki, has_pages, html_url, archived, disabled,
                is_fork, default_branch, homepage
            FROM repositories
            WHERE account_id = ?1 AND is_starred = 1"#,
        )
        .bind(account_id)
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load repository sync snapshots: {err}")))?;

        let repository_ids = rows.iter().map(|row| row.github_id).collect::<Vec<_>>();
        let topics_by_repository =
            load_repository_topics_by_repository_ids(self.pool(), &repository_ids).await?;

        let mut snapshots = HashMap::new();
        for row in rows {
            let repository_id = row.github_id;
            snapshots.insert(
                repository_id,
                RepositorySyncSnapshot {
                    id: row.id,
                    github_id: repository_id,
                    owner_login: row.owner_login,
                    owner_type: row.owner_type,
                    name: row.name,
                    full_name: row.full_name,
                    description: row.description,
                    primary_language: row.primary_language,
                    language: row.language,
                    license: row.license,
                    visibility: row.visibility,
                    stargazers_count: row.stargazers_count,
                    watchers_count: row.watchers_count,
                    forks_count: row.forks_count,
                    open_issues_count: row.open_issues_count,
                    size: row.size,
                    starred_at: row.starred_at,
                    created_at: row.created_at,
                    updated_at: row.updated_at,
                    pushed_at: row.pushed_at,
                    has_issues: row.has_issues,
                    has_discussions: row.has_discussions,
                    has_wiki: row.has_wiki,
                    has_pages: row.has_pages,
                    html_url: row.html_url,
                    archived: row.archived,
                    disabled: row.disabled,
                    is_fork: row.is_fork,
                    default_branch: row.default_branch,
                    homepage: row.homepage,
                    topics: topics_by_repository
                        .get(&repository_id)
                        .cloned()
                        .unwrap_or_default(),
                },
            );
        }

        Ok(snapshots)
    }

    pub async fn get_repository(&self, id: i64) -> AppResult<Option<Repository>> {
        load_repository(self.pool(), id).await
    }

    pub async fn list_repositories(
        &self,
        account_id: i64,
        input: &RepositoryListInput,
    ) -> AppResult<Vec<RepositoryBrowseRow>> {
        validate_repository_list_input(input)?;

        let query_text = input
            .query
            .as_deref()
            .map(normalize_filter_value)
            .filter(|value| !value.is_empty());
        let query_pattern = query_text
            .as_ref()
            .map(|value| format!("%{}%", escape_like(value)));
        let analysis_status = input.analysis_status.as_deref().map(normalize_filter_value);
        let languages = input
            .languages
            .iter()
            .map(|value| normalize_filter_value(value))
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>();
        let topics = input
            .topics
            .iter()
            .map(|value| normalize_filter_value(value))
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>();

        let mut builder = QueryBuilder::<sqlx::Sqlite>::new(
            r#"SELECT
                r.id,
                COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) AS full_name,
                r.description,
                COALESCE(r.primary_language, r.language) AS primary_language,
                r.starred_at,
                r.pushed_at,
                r.archived,
                COALESCE(r.stargazers_count, r.stars, 0) AS stargazers_count,
                a.repository_id,
                a.summary,
                a.quality_score,
                a.risk_level
            FROM repositories r
            LEFT JOIN repo_analyses a ON a.repository_id = r.id
            WHERE r.account_id = "#,
        );
        builder.push_bind(account_id);
        builder.push(" AND r.is_starred = 1");

        if let Some(archived) = input.archived {
            builder.push(" AND COALESCE(r.archived, 0) = ");
            builder.push_bind(archived);
        }

        match analysis_status.as_deref() {
            Some("ready") => {
                builder.push(" AND a.repository_id IS NOT NULL");
            }
            Some("pending") => {
                builder.push(" AND a.repository_id IS NULL");
            }
            _ => {}
        };

        if let Some(from) = input.starred_from.as_deref() {
            builder.push(" AND r.starred_at >= ");
            builder.push_bind(from);
        }

        if let Some(to) = input.starred_to.as_deref() {
            builder.push(" AND r.starred_at <= ");
            builder.push_bind(to);
        }

        if let Some(after) = input.pushed_after.as_deref() {
            builder.push(" AND r.pushed_at > ");
            builder.push_bind(after);
        }

        if !languages.is_empty() {
            builder.push(" AND LOWER(COALESCE(r.primary_language, r.language, '')) IN (");
            let mut separated = builder.separated(", ");
            for language in languages {
                separated.push_bind(language);
            }
            separated.push_unseparated(")");
        }

        if !topics.is_empty() {
            builder.push(
                " AND EXISTS (SELECT 1 FROM repository_topics topic_filter WHERE topic_filter.repository_id = r.id AND LOWER(topic_filter.topic) IN (",
            );
            let mut separated = builder.separated(", ");
            for topic in topics {
                separated.push_bind(topic);
            }
            separated.push_unseparated("))");
        }

        if let Some(pattern) = query_pattern {
            builder.push(
                r#" AND (
                    LOWER(COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name)) LIKE "#,
            );
            builder.push_bind(pattern.clone());
            builder.push(" ESCAPE '\\' OR LOWER(COALESCE(r.description, '')) LIKE ");
            builder.push_bind(pattern.clone());
            builder
                .push(" ESCAPE '\\' OR LOWER(COALESCE(r.primary_language, r.language, '')) LIKE ");
            builder.push_bind(pattern.clone());
            builder.push(
                r#" ESCAPE '\' OR EXISTS (
                    SELECT 1
                    FROM repository_topics topic_query
                    WHERE topic_query.repository_id = r.id
                        AND LOWER(topic_query.topic) LIKE "#,
            );
            builder.push_bind(pattern);
            builder.push(" ESCAPE '\\'))");
        }

        builder.push(" ORDER BY ");
        match input
            .sort
            .as_deref()
            .map(normalize_filter_value)
            .unwrap_or_else(|| "default".to_string())
            .as_str()
        {
            "recently_starred" => builder.push(
                "r.starred_at DESC, COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) ASC",
            ),
            "recently_active" => builder.push(
                "r.pushed_at DESC, COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) ASC",
            ),
            "star_count" => builder.push(
                "COALESCE(r.stargazers_count, r.stars, 0) DESC, COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) ASC",
            ),
            "name" => builder.push(
                "COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) ASC",
            ),
            "ai_quality" => builder.push(
                "a.quality_score DESC, r.starred_at DESC, COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) ASC",
            ),
            "ai_risk" => builder.push(
                "CASE LOWER(COALESCE(a.risk_level, '')) WHEN 'critical' THEN 4 WHEN 'high' THEN 3 WHEN 'medium' THEN 2 WHEN 'low' THEN 1 ELSE 0 END DESC, r.starred_at DESC, COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) ASC",
            ),
            _ => builder.push(
                "(a.repository_id IS NOT NULL) DESC, r.starred_at DESC, COALESCE(r.full_name, r.owner_login || '/' || r.name, r.owner || '/' || r.name, r.name) ASC",
            ),
        };

        let rows = builder
            .build_query_as::<(
                i64,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<bool>,
                i64,
                Option<i64>,
                Option<String>,
                Option<i64>,
                Option<String>,
            )>()
            .fetch_all(self.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!("list repositories for account {account_id}: {err}"))
            })?;

        let mut rows = rows
            .into_iter()
            .map(
                |(
                    id,
                    full_name,
                    description,
                    primary_language,
                    starred_at,
                    pushed_at,
                    archived,
                    stargazers_count,
                    analysis_repository_id,
                    summary,
                    quality_score,
                    risk_level,
                )| RepositoryBrowseRow {
                    id,
                    full_name,
                    description,
                    primary_language,
                    topics: vec![],
                    starred_at,
                    pushed_at,
                    archived: archived.unwrap_or(false),
                    analysis_status: if analysis_repository_id.is_some() {
                        "ready".to_string()
                    } else {
                        "pending".to_string()
                    },
                    quality_score,
                    risk_level,
                    ai_summary_snippet: summary.map(summary_snippet),
                    stargazers_count,
                },
            )
            .collect::<Vec<_>>();

        hydrate_browse_topics(self.pool(), &mut rows).await?;
        Ok(rows)
    }

    pub async fn first_unanalyzed_starred_repository(
        &self,
        account_id: i64,
    ) -> AppResult<Option<Repository>> {
        let row = sqlx::query_as::<_, (i64,)>(
            r#"SELECT r.id
            FROM repositories r
            LEFT JOIN repo_analyses a ON a.repository_id = r.id
            WHERE r.account_id = ?1 AND r.is_starred = 1 AND a.repository_id IS NULL
            ORDER BY r.id ASC
            LIMIT 1"#,
        )
        .bind(account_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "select first unanalyzed starred repository for account {account_id}: {err}"
            ))
        })?;

        match row {
            Some((repository_id,)) => load_repository(self.pool(), repository_id).await,
            None => Ok(None),
        }
    }

    pub async fn get_repository_for_account(
        &self,
        account_id: i64,
        id: i64,
    ) -> AppResult<Option<Repository>> {
        load_repository_for_account(self.pool(), id, Some(account_id)).await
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
        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!(
                "begin save repo analysis transaction for repository {repository_id}: {err}"
            ))
        })?;

        upsert_repo_analysis_with_connection(tx.as_mut(), repository_id, output).await?;
        mark_repo_embeddings_stale_with_connection(tx.as_mut(), repository_id).await?;

        if let Some(usage) = usage {
            insert_usage_with_connection(tx.as_mut(), usage).await.map_err(|err| match err {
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

    pub async fn get_repo_analysis(
        &self,
        repository_id: i64,
    ) -> AppResult<Option<RepoAnalysisRow>> {
        let row = sqlx::query_as::<_, (i64, String, i64, i64, String, i64, String)>(
            r#"SELECT
                repository_id,
                summary,
                quality_score,
                activity_score,
                risk_level,
                COALESCE(unixepoch(updated_at), unixepoch(created_at), 0) AS updated_at_ts,
                analysis_json
            FROM repo_analyses
            WHERE repository_id = ?1"#,
        )
        .bind(repository_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "get repo analysis for repository {repository_id}: {err}"
            ))
        })?;

        let Some((
            repository_id,
            summary,
            quality_score,
            activity_score,
            risk_level,
            updated_at_ts,
            analysis_json,
        )) = row
        else {
            return Ok(None);
        };

        let parsed: RepoAnalysisOutput = serde_json::from_str(&analysis_json).map_err(|err| {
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
            updated_at_ts,
            analysis_json,
        }))
    }

    pub async fn repository_ids_with_analysis(
        &self,
        repository_ids: &[i64],
    ) -> AppResult<HashSet<i64>> {
        let mut analyzed = HashSet::new();
        for chunk in repository_ids.chunks(500) {
            if chunk.is_empty() {
                continue;
            }

            let mut builder = QueryBuilder::<sqlx::Sqlite>::new(
                "SELECT repository_id FROM repo_analyses WHERE repository_id IN (",
            );
            let mut separated = builder.separated(", ");
            for repository_id in chunk {
                separated.push_bind(*repository_id);
            }
            separated.push_unseparated(")");

            let rows = builder
                .build_query_as::<(i64,)>()
                .fetch_all(self.pool())
                .await
                .map_err(|err| {
                    AppError::Storage(format!("bulk load repository analysis ids: {err}"))
                })?;
            analyzed.extend(rows.into_iter().map(|(repository_id,)| repository_id));
        }

        Ok(analyzed)
    }

    pub async fn repository_full_names_by_ids(
        &self,
        account_id: i64,
        repository_ids: &[i64],
    ) -> AppResult<HashMap<i64, String>> {
        let mut labels = HashMap::new();
        for chunk in repository_ids.chunks(500) {
            if chunk.is_empty() {
                continue;
            }

            let mut builder = QueryBuilder::<sqlx::Sqlite>::new(
                "SELECT id, full_name FROM repositories WHERE account_id = ",
            );
            builder.push_bind(account_id);
            builder.push(" AND id IN (");
            let mut separated = builder.separated(", ");
            for repository_id in chunk {
                separated.push_bind(*repository_id);
            }
            separated.push_unseparated(")");

            let rows = builder
                .build_query_as::<(i64, String)>()
                .fetch_all(self.pool())
                .await
                .map_err(|err| {
                    AppError::Storage(format!(
                        "bulk load repository labels for account {account_id}: {err}"
                    ))
                })?;
            labels.extend(rows);
        }

        Ok(labels)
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
            upsert_collection_with_connection(tx.as_mut(), title, description, summary_json)
                .await?;
        replace_collection_items_with_connection(tx.as_mut(), collection_id, items).await?;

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
        .map_err(|err| AppError::Storage(format!("get collection {collection_id}: {err}")))?;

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

    pub async fn collection_items(&self, collection_id: i64) -> AppResult<Vec<CollectionItemRow>> {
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
            .map(
                |(id, collection_id, repository_id, reason)| CollectionItemRow {
                    id,
                    collection_id,
                    repository_id,
                    reason,
                },
            )
            .collect())
    }
}

fn validate_repository_list_input(input: &RepositoryListInput) -> AppResult<()> {
    if let Some(status) = input.analysis_status.as_deref().map(normalize_filter_value) {
        if !matches!(status.as_str(), "all" | "ready" | "pending") {
            return Err(AppError::Config(format!(
                "unsupported repository analysis_status '{status}'"
            )));
        }
    }

    if let Some(sort) = input.sort.as_deref().map(normalize_filter_value) {
        if !matches!(
            sort.as_str(),
            "default"
                | "recently_starred"
                | "recently_active"
                | "star_count"
                | "name"
                | "ai_quality"
                | "ai_risk"
        ) {
            return Err(AppError::Config(format!(
                "unsupported repository sort '{sort}'"
            )));
        }
    }

    Ok(())
}

async fn hydrate_browse_topics(
    pool: &sqlx::SqlitePool,
    rows: &mut [RepositoryBrowseRow],
) -> AppResult<()> {
    if rows.is_empty() {
        return Ok(());
    }

    let mut builder = QueryBuilder::<sqlx::Sqlite>::new(
        r#"SELECT repository_id, topic
        FROM repository_topics
        WHERE repository_id IN ("#,
    );
    let mut separated = builder.separated(", ");
    for row in rows.iter() {
        separated.push_bind(row.id);
    }
    separated.push_unseparated(") ORDER BY topic ASC");

    let topic_rows = builder
        .build_query_as::<(i64, String)>()
        .fetch_all(pool)
        .await
        .map_err(|err| AppError::Storage(format!("hydrate repository browser topics: {err}")))?;

    let mut topics_by_repository = HashMap::<i64, Vec<String>>::new();
    for (repository_id, topic) in topic_rows {
        topics_by_repository
            .entry(repository_id)
            .or_default()
            .push(topic);
    }

    for row in rows {
        row.topics = topics_by_repository.remove(&row.id).unwrap_or_default();
    }

    Ok(())
}

fn normalize_filter_value(value: &str) -> String {
    value.trim().to_lowercase()
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn summary_snippet(summary: String) -> String {
    const MAX_CHARS: usize = 200;
    let summary = summary.trim();
    if summary.chars().count() <= MAX_CHARS {
        return summary.to_string();
    }

    summary.chars().take(MAX_CHARS).collect()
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

async fn mark_repo_embeddings_stale_with_connection(
    conn: &mut sqlx::SqliteConnection,
    repository_id: i64,
) -> AppResult<()> {
    sqlx::query(
        r#"UPDATE repo_embedding_status
        SET status = 'stale',
            error_message = NULL
        WHERE repo_id = ?1
          AND status = 'embedded'"#,
    )
    .bind(repository_id)
    .execute(conn)
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "mark repo embeddings stale for repository {repository_id}: {err}"
        ))
    })?;

    Ok(())
}

pub(crate) async fn upsert_repository_with_connection(
    conn: &mut sqlx::SqliteConnection,
    input: &RepositoryInput,
) -> AppResult<i64> {
    let normalized_topics = normalize_topics(&input.topics);

    sqlx::query(
        r#"INSERT INTO repositories (
            account_id, github_id, owner, name, full_name, owner_login, owner_type, description,
            primary_language, language, license, visibility, archived, disabled, is_fork,
            default_branch, homepage, stars, stargazers_count, watchers_count, forks, forks_count,
            open_issues_count, size, starred_at, created_at, updated_at, pushed_at, has_issues,
            has_discussions, has_wiki, has_pages, html_url, is_starred
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
            ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29,
            ?30, ?31, ?32, ?33, ?34
        )
        ON CONFLICT(account_id, github_id) DO UPDATE SET
            owner = excluded.owner,
            name = excluded.name,
            full_name = excluded.full_name,
            owner_login = excluded.owner_login,
            owner_type = excluded.owner_type,
            description = excluded.description,
            primary_language = excluded.primary_language,
            language = excluded.language,
            license = excluded.license,
            visibility = excluded.visibility,
            archived = excluded.archived,
            disabled = excluded.disabled,
            is_fork = excluded.is_fork,
            default_branch = excluded.default_branch,
            homepage = excluded.homepage,
            stars = excluded.stars,
            stargazers_count = excluded.stargazers_count,
            watchers_count = excluded.watchers_count,
            forks = excluded.forks,
            forks_count = excluded.forks_count,
            open_issues_count = excluded.open_issues_count,
            size = excluded.size,
            starred_at = excluded.starred_at,
            created_at = excluded.created_at,
            updated_at = excluded.updated_at,
            pushed_at = excluded.pushed_at,
            has_issues = excluded.has_issues,
            has_discussions = excluded.has_discussions,
            has_wiki = excluded.has_wiki,
            has_pages = excluded.has_pages,
            html_url = excluded.html_url,
            is_starred = excluded.is_starred,
            synced_at = CURRENT_TIMESTAMP"#,
    )
    .bind(input.account_id)
    .bind(input.github_id)
    .bind(&input.owner_login)
    .bind(&input.name)
    .bind(&input.full_name)
    .bind(&input.owner_login)
    .bind(&input.owner_type)
    .bind(&input.description)
    .bind(&input.language)
    .bind(&input.language)
    .bind(&input.license)
    .bind(&input.visibility)
    .bind(input.archived)
    .bind(input.disabled)
    .bind(input.is_fork)
    .bind(&input.default_branch)
    .bind(&input.homepage)
    .bind(input.stargazers_count)
    .bind(input.stargazers_count)
    .bind(input.watchers_count)
    .bind(input.forks_count)
    .bind(input.forks_count)
    .bind(input.open_issues_count)
    .bind(input.size)
    .bind(&input.starred_at)
    .bind(&input.created_at)
    .bind(&input.updated_at)
    .bind(&input.pushed_at)
    .bind(input.has_issues)
    .bind(input.has_discussions)
    .bind(input.has_wiki)
    .bind(input.has_pages)
    .bind(&input.html_url)
    .bind(input.is_starred)
    .execute(&mut *conn)
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "upsert repository {} for account {}: {err}",
            input.github_id, input.account_id
        ))
    })?;

    let (id,) = sqlx::query_as::<_, (i64,)>(
        "SELECT id FROM repositories WHERE account_id = ?1 AND github_id = ?2",
    )
    .bind(input.account_id)
    .bind(input.github_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "get repository id {} for account {}: {err}",
            input.github_id, input.account_id
        ))
    })?;

    replace_repository_topics_with_connection(conn, id, &normalized_topics).await?;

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
    .map_err(|err| {
        AppError::Storage(format!(
            "mark repositories as unstarred for account {account_id}: {err}"
        ))
    })?;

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

async fn load_repository(pool: &sqlx::SqlitePool, id: i64) -> AppResult<Option<Repository>> {
    load_repository_for_account(pool, id, None).await
}

async fn load_repository_for_account(
    pool: &sqlx::SqlitePool,
    id: i64,
    account_id: Option<i64>,
) -> AppResult<Option<Repository>> {
    let row = sqlx::query_as::<_, RepositoryRow>(
        r#"SELECT
            id,
            account_id,
            github_id,
            name,
            COALESCE(full_name, owner_login || '/' || name, owner || '/' || name, name) AS full_name,
            COALESCE(owner_login, owner) AS owner_login,
            owner_type,
            description,
            language,
            license,
            visibility,
            archived,
            disabled,
            is_fork,
            default_branch,
            homepage,
            COALESCE(stargazers_count, stars, 0) AS stargazers_count,
            COALESCE(watchers_count, stars, 0) AS watchers_count,
            COALESCE(forks_count, forks, 0) AS forks_count,
            open_issues_count,
            size,
            starred_at,
            created_at,
            updated_at,
            pushed_at,
            has_issues,
            has_discussions,
            has_wiki,
            has_pages,
            html_url,
            is_starred
        FROM repositories
        WHERE id = ?1 AND (?2 IS NULL OR account_id = ?2)"#,
    )
    .bind(id)
    .bind(account_id)
    .fetch_optional(pool)
    .await
    .map_err(|err| AppError::Storage(format!("get repository {id}: {err}")))?;

    let Some(row) = row else {
        return Ok(None);
    };

    let topics = load_repository_topics_by_id(pool, row.id).await?;

    Ok(Some(Repository {
        id: row.id,
        account_id: row.account_id,
        github_id: row.github_id,
        name: row.name,
        full_name: row.full_name,
        owner_login: row.owner_login,
        owner_type: row.owner_type,
        description: row.description,
        topics,
        language: row.language,
        license: row.license,
        visibility: row.visibility,
        archived: row.archived,
        disabled: row.disabled,
        is_fork: row.is_fork,
        default_branch: row.default_branch,
        homepage: row.homepage,
        stargazers_count: row.stargazers_count,
        watchers_count: row.watchers_count,
        forks_count: row.forks_count,
        open_issues_count: row.open_issues_count,
        size: row.size,
        starred_at: row.starred_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
        pushed_at: row.pushed_at,
        has_issues: row.has_issues,
        has_discussions: row.has_discussions,
        has_wiki: row.has_wiki,
        has_pages: row.has_pages,
        html_url: row.html_url,
        is_starred: row.is_starred,
    }))
}

async fn load_repository_topics_by_id(
    pool: &sqlx::SqlitePool,
    repository_id: i64,
) -> AppResult<Vec<String>> {
    sqlx::query_as::<_, (String,)>(
        r#"SELECT topic
        FROM repository_topics
        WHERE repository_id = ?1
        ORDER BY topic ASC"#,
    )
    .bind(repository_id)
    .fetch_all(pool)
    .await
    .map(|rows| rows.into_iter().map(|(topic,)| topic).collect())
    .map_err(|err| {
        AppError::Storage(format!(
            "list repository topics for repository {repository_id}: {err}"
        ))
    })
}

async fn load_repository_topics_by_repository_ids(
    pool: &sqlx::SqlitePool,
    repository_ids: &[i64],
) -> AppResult<HashMap<i64, Vec<String>>> {
    if repository_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let mut builder = QueryBuilder::<sqlx::Sqlite>::new(
        r#"SELECT repository_id, topic
        FROM repository_topics
        WHERE repository_id IN ("#,
    );
    let mut separated = builder.separated(", ");
    for repository_id in repository_ids {
        separated.push_bind(*repository_id);
    }
    separated.push_unseparated(") ORDER BY repository_id ASC, topic ASC");

    let topic_rows = builder
        .build_query_as::<(i64, String)>()
        .fetch_all(pool)
        .await
        .map_err(|err| AppError::Storage(format!("bulk load repository topics: {err}")))?;

    let mut topics_by_repository: HashMap<i64, Vec<String>> = HashMap::new();
    for (repository_id, topic) in topic_rows {
        topics_by_repository
            .entry(repository_id)
            .or_default()
            .push(topic);
    }

    Ok(topics_by_repository)
}

async fn replace_repository_topics_with_connection(
    conn: &mut sqlx::SqliteConnection,
    repository_id: i64,
    topics: &[String],
) -> AppResult<()> {
    sqlx::query(
        r#"DELETE FROM repository_topics
        WHERE repository_id = ?1"#,
    )
    .bind(repository_id)
    .execute(&mut *conn)
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "clear repository topics for repository {repository_id}: {err}"
        ))
    })?;

    for topic in topics {
        sqlx::query(
            r#"INSERT INTO repository_topics (repository_id, topic)
            VALUES (?1, ?2)"#,
        )
        .bind(repository_id)
        .bind(topic)
        .execute(&mut *conn)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "insert repository topic '{topic}' for repository {repository_id}: {err}"
            ))
        })?;
    }

    Ok(())
}

fn normalize_topics(topics: &[String]) -> Vec<String> {
    topics
        .iter()
        .map(|topic| topic.trim().to_lowercase())
        .filter(|topic| !topic.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub async fn ensure_account_storage_initialized(
    app_data_dir: &Path,
    storage_key: &str,
) -> AppResult<AccountStoragePaths> {
    let account_dir = app_data_dir.join("accounts").join(storage_key);
    let sqlite_path = account_dir.join("app.sqlite");
    let vector_path = account_dir.join("vectors");

    create_dir_all_blocking(account_dir.clone(), "create account storage directory").await?;
    if !path_exists_blocking(sqlite_path.clone()).await? {
        let db = Db::connect(&sqlite_path).await?;
        db.pool().close().await;
    }
    create_dir_all_blocking(vector_path.clone(), "create account vector directory").await?;

    Ok(AccountStoragePaths {
        sqlite_path,
        vector_path,
    })
}

async fn create_dir_all_blocking(path: PathBuf, context: &'static str) -> AppResult<()> {
    tokio::task::spawn_blocking(move || std::fs::create_dir_all(path))
        .await
        .map_err(|err| AppError::Storage(format!("join {context} task: {err}")))?
        .map_err(|err| AppError::Storage(format!("{context}: {err}")))
}

async fn path_exists_blocking(path: PathBuf) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || path.exists())
        .await
        .map_err(|err| AppError::Storage(format!("join path existence task: {err}")))
}

async fn accounts_use_stable_identity(pool: &sqlx::SqlitePool) -> AppResult<bool> {
    let columns = sqlx::query_as::<_, (i64, String, String, i64, Option<String>, i64)>(
        "PRAGMA table_info(accounts)",
    )
    .fetch_all(pool)
    .await
    .map_err(|err| AppError::Storage(format!("inspect accounts schema: {err}")))?;

    let has_github_user_id = columns
        .iter()
        .any(|(_, name, _, _, _, _)| name == "github_user_id");
    let has_storage_key = columns
        .iter()
        .any(|(_, name, _, _, _, _)| name == "storage_key");

    Ok(has_github_user_id && has_storage_key)
}

async fn upsert_account_legacy(
    connection: &mut sqlx::SqliteConnection,
    github_login: &str,
) -> AppResult<i64> {
    sqlx::query(
        r#"INSERT INTO accounts (github_login, github_token)
        VALUES (?1, ?2)
        ON CONFLICT(github_login) DO UPDATE SET
            github_token = excluded.github_token,
            updated_at = CURRENT_TIMESTAMP"#,
    )
    .bind(github_login)
    .bind("")
    .execute(&mut *connection)
    .await
    .map_err(|err| AppError::Storage(err.to_string()))?;

    let (id,) = sqlx::query_as::<_, (i64,)>("SELECT id FROM accounts WHERE github_login = ?1")
        .bind(github_login)
        .fetch_one(&mut *connection)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

    Ok(id)
}

async fn upsert_account_identity_stable(
    connection: &mut sqlx::SqliteConnection,
    github_user_id: i64,
    github_login: &str,
    adopt_account_id: Option<i64>,
) -> AppResult<i64> {
    let storage_key = github_user_id.to_string();

    if let Some(adopt_account_id) = adopt_account_id {
        let adopted_active_row = sqlx::query(
            r#"UPDATE accounts
            SET github_user_id = ?1,
                storage_key = ?2,
                github_login = ?3,
                github_token = ?4,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?5
              AND github_user_id IS NULL"#,
        )
        .bind(github_user_id)
        .bind(&storage_key)
        .bind(github_login)
        .bind("")
        .bind(adopt_account_id)
        .execute(&mut *connection)
        .await
        .map_err(|err| AppError::Storage(format!("adopt active legacy account row: {err}")))?;

        if adopted_active_row.rows_affected() > 0 {
            let (id,) =
                sqlx::query_as::<_, (i64,)>("SELECT id FROM accounts WHERE github_user_id = ?1")
                    .bind(github_user_id)
                    .fetch_one(&mut *connection)
                    .await
                    .map_err(|err| AppError::Storage(err.to_string()))?;

            return Ok(id);
        }
    }

    let adopted_existing_row = sqlx::query(
        r#"UPDATE accounts
        SET github_user_id = ?1,
            storage_key = ?2,
            github_login = ?3,
            github_token = ?4,
            updated_at = CURRENT_TIMESTAMP
        WHERE github_login = ?3
          AND github_user_id IS NULL"#,
    )
    .bind(github_user_id)
    .bind(&storage_key)
    .bind(github_login)
    .bind("")
    .execute(&mut *connection)
    .await
    .map_err(|err| AppError::Storage(format!("adopt legacy account identity row: {err}")))?;

    if adopted_existing_row.rows_affected() > 0 {
        let (id,) =
            sqlx::query_as::<_, (i64,)>("SELECT id FROM accounts WHERE github_user_id = ?1")
                .bind(github_user_id)
                .fetch_one(&mut *connection)
                .await
                .map_err(|err| AppError::Storage(err.to_string()))?;

        return Ok(id);
    }

    sqlx::query(
        r#"INSERT INTO accounts (github_user_id, storage_key, github_login, github_token)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(github_user_id) DO UPDATE SET
            github_login = excluded.github_login,
            github_token = excluded.github_token,
            storage_key = excluded.storage_key,
            updated_at = CURRENT_TIMESTAMP"#,
    )
    .bind(github_user_id)
    .bind(&storage_key)
    .bind(github_login)
    .bind("")
    .execute(&mut *connection)
    .await
    .map_err(|err| AppError::Storage(err.to_string()))?;

    let (id,) = sqlx::query_as::<_, (i64,)>("SELECT id FROM accounts WHERE github_user_id = ?1")
        .bind(github_user_id)
        .fetch_one(&mut *connection)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

    Ok(id)
}

fn account_token_secret_key(account_id: i64) -> String {
    account_secret_key(account_id, SecretKind::GithubToken)
}

async fn set_active_account_id(db: &Db, active_account_id: Option<i64>) -> AppResult<()> {
    sqlx::query(
        r#"INSERT INTO app_settings (id, active_account_id)
        VALUES (1, ?1)
        ON CONFLICT(id) DO UPDATE SET active_account_id = excluded.active_account_id"#,
    )
    .bind(active_account_id)
    .execute(db.pool())
    .await
    .map_err(|_| AppError::Storage("update active GitHub account failed".to_string()))?;
    Ok(())
}

fn restore_account_secret(
    secret_store: &dyn super::SecretStore,
    key: &str,
    previous_secret: Option<String>,
) -> AppResult<()> {
    match previous_secret {
        Some(value) => secret_store.set_secret(key, &value),
        None => secret_store.delete_secret(key),
    }
}

async fn durable_active_account_id(db: &Db) -> Result<Option<i64>, ()> {
    sqlx::query_scalar::<_, Option<i64>>("SELECT active_account_id FROM app_settings WHERE id = 1")
        .fetch_optional(db.pool())
        .await
        .map_err(|_| ())
        .map(Option::flatten)
}

fn secret_matches(
    secret_store: &dyn super::SecretStore,
    key: &str,
    expected: Option<&str>,
) -> bool {
    matches!(secret_store.get_secret(key), Ok(actual) if actual.as_deref() == expected)
}

fn restore_account_secret_verified(
    secret_store: &dyn super::SecretStore,
    key: &str,
    previous_secret: Option<&str>,
) -> bool {
    match previous_secret {
        Some(value) => {
            let _ = secret_store.set_secret(key, value);
        }
        None => {
            let _ = secret_store.delete_secret(key);
        }
    }
    secret_matches(secret_store, key, previous_secret)
}

async fn restore_github_session_verified(
    db: &Db,
    snapshot: &GitHubSessionSnapshot,
    secret_store: &dyn super::SecretStore,
) -> bool {
    let _ = set_active_account_id(db, snapshot.active_account_id).await;
    let key = secret_key_for(None, "github_token");
    let secret_verified =
        restore_account_secret_verified(secret_store, &key, snapshot.controller_token.as_deref());
    let active_account_verified = matches!(
        durable_active_account_id(db).await,
        Ok(active_account_id) if active_account_id == snapshot.active_account_id
    );
    active_account_verified && secret_verified
}

async fn reconcile_github_session_after_transaction_error(
    db: &Db,
    target_account_id: i64,
    new_token: &str,
    snapshot: &GitHubSessionSnapshot,
    secret_store: &dyn super::SecretStore,
) -> AppResult<()> {
    let key = secret_key_for(None, "github_token");
    match durable_active_account_id(db).await {
        Ok(Some(active_account_id))
            if active_account_id == target_account_id
                && secret_matches(secret_store, &key, Some(new_token)) =>
        {
            Ok(())
        }
        Ok(_) => {
            let _ = restore_github_session_verified(db, snapshot, secret_store).await;
            Err(AppError::Storage(
                "GitHub session persistence reconciliation failed".to_string(),
            ))
        }
        Err(()) => {
            let _ = restore_github_session_verified(db, snapshot, secret_store).await;
            Err(AppError::Storage(
                "GitHub session persistence state is ambiguous".to_string(),
            ))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DurableAccountIdentityState {
    ExpectedAndClear,
    ExpectedWithPlaintext,
    Other,
}

async fn durable_account_identity_state(
    db: &Db,
    account_id: i64,
    expected_github_user_id: Option<i64>,
    expected_login: &str,
) -> Result<DurableAccountIdentityState, ()> {
    sqlx::query_as::<_, (Option<i64>, String, String)>(
        "SELECT github_user_id, github_login, github_token FROM accounts WHERE id = ?1",
    )
    .bind(account_id)
    .fetch_optional(db.pool())
    .await
    .map_err(|_| ())
    .map(|row| match row {
        Some((github_user_id, github_login, github_token))
            if github_user_id == expected_github_user_id && github_login == expected_login =>
        {
            if github_token.is_empty() {
                DurableAccountIdentityState::ExpectedAndClear
            } else {
                DurableAccountIdentityState::ExpectedWithPlaintext
            }
        }
        _ => DurableAccountIdentityState::Other,
    })
}

async fn clear_durable_account_plaintext_token(db: &Db, account_id: i64) {
    let _ = sqlx::query("UPDATE accounts SET github_token = '' WHERE id = ?1")
        .bind(account_id)
        .execute(db.pool())
        .await;
}

fn ensure_account_secret_exact(
    secret_store: &dyn super::SecretStore,
    key: &str,
    token: &str,
) -> bool {
    let _ = secret_store.set_secret(key, token);
    secret_matches(secret_store, key, Some(token))
}

async fn reconcile_account_identity_after_commit_error(
    db: &Db,
    account_id: i64,
    expected_github_user_id: Option<i64>,
    expected_login: &str,
    new_token: &str,
    previous_secret: Option<&str>,
    secret_store: &dyn super::SecretStore,
) -> AppResult<()> {
    let key = account_token_secret_key(account_id);
    match durable_account_identity_state(db, account_id, expected_github_user_id, expected_login)
        .await
    {
        Ok(DurableAccountIdentityState::ExpectedAndClear) => {
            if ensure_account_secret_exact(secret_store, &key, new_token) {
                Ok(())
            } else {
                Err(AppError::Storage(
                    "account identity persistence reconciliation failed".to_string(),
                ))
            }
        }
        Ok(DurableAccountIdentityState::ExpectedWithPlaintext) => {
            clear_durable_account_plaintext_token(db, account_id).await;
            let compensation_verified = matches!(
                durable_account_identity_state(
                    db,
                    account_id,
                    expected_github_user_id,
                    expected_login,
                )
                .await,
                Ok(DurableAccountIdentityState::ExpectedAndClear)
            );
            if compensation_verified && ensure_account_secret_exact(secret_store, &key, new_token) {
                return Ok(());
            }
            let _ = restore_account_secret_verified(secret_store, &key, previous_secret);
            Err(AppError::Storage(
                "account identity persistence reconciliation failed".to_string(),
            ))
        }
        Ok(DurableAccountIdentityState::Other) => {
            let _ = restore_account_secret_verified(secret_store, &key, previous_secret);
            Err(AppError::Storage(
                "account identity persistence reconciliation failed".to_string(),
            ))
        }
        Err(()) => Err(AppError::Storage(
            "account identity persistence state is ambiguous".to_string(),
        )),
    }
}

fn account_token_persistence_error(
    operation: &str,
    rollback_failed: bool,
    restore_failed: bool,
) -> AppError {
    let mut message = operation.to_string();
    if rollback_failed {
        message.push_str("; SQL rollback also failed");
    }
    if restore_failed {
        message.push_str("; restoring the previous account secret also failed");
    }
    AppError::Storage(message)
}

fn github_session_persistence_error(
    operation: &str,
    rollback_failed: bool,
    restore_failed: bool,
) -> AppError {
    let mut message = operation.to_string();
    if rollback_failed {
        message.push_str("; restoring the previous active account also failed");
    }
    if restore_failed {
        message.push_str("; restoring the previous controller secret also failed");
    }
    AppError::Storage(message)
}

fn restore_account_secrets_after_error(
    secret_store: &dyn super::SecretStore,
    snapshots: &[(String, Option<String>)],
    error: AppError,
) -> AppError {
    let mut rollback_error = None;
    for (key, value) in snapshots {
        let result = match value {
            Some(value) => secret_store.set_secret(key, value),
            None => secret_store.delete_secret(key),
        };
        if rollback_error.is_none() {
            rollback_error = result.err();
        }
    }
    match rollback_error {
        Some(rollback_error) => AppError::Storage(format!(
            "{error}; restoring account secrets also failed: {rollback_error}"
        )),
        None => error,
    }
}

fn non_empty_secret(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

#[cfg(test)]
mod reconciliation_tests {
    use super::{
        account_token_secret_key, reconcile_account_identity_after_commit_error,
        reconcile_github_session_after_transaction_error, set_active_account_id,
        GitHubSessionSnapshot,
    };
    use crate::{
        error::{AppError, AppResult},
        storage::{secrets::secret_key_for, Db, InMemorySecretStore, SecretStore},
    };

    struct RestoreFailSecretStore {
        inner: InMemorySecretStore,
        rejected_value: &'static str,
    }

    impl RestoreFailSecretStore {
        fn new(rejected_value: &'static str) -> Self {
            Self {
                inner: InMemorySecretStore::default(),
                rejected_value,
            }
        }
    }

    impl SecretStore for RestoreFailSecretStore {
        fn set_secret(&self, key: &str, value: &str) -> AppResult<()> {
            if value == self.rejected_value {
                return Err(AppError::Storage(format!(
                    "injected restore failure for {value}"
                )));
            }
            self.inner.set_secret(key, value)
        }

        fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
            self.inner.get_secret(key)
        }

        fn delete_secret(&self, key: &str) -> AppResult<()> {
            self.inner.delete_secret(key)
        }
    }

    async fn seed_account_identity(db: &Db, github_user_id: i64, github_login: &str) -> i64 {
        sqlx::query(
            r#"INSERT INTO accounts (github_user_id, storage_key, github_login, github_token)
            VALUES (?1, ?2, ?3, '')"#,
        )
        .bind(github_user_id)
        .bind(github_user_id.to_string())
        .bind(github_login)
        .execute(db.pool())
        .await
        .unwrap()
        .last_insert_rowid()
    }

    #[tokio::test]
    async fn github_session_reconciliation_accepts_durable_target_with_new_token() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = InMemorySecretStore::default();
        set_active_account_id(&db, Some(22)).await.unwrap();
        store
            .set_secret(
                &secret_key_for(None, "github_token"),
                "new-controller-token",
            )
            .unwrap();
        let snapshot = GitHubSessionSnapshot {
            active_account_id: Some(11),
            controller_token: Some("old-controller-token".to_string()),
        };

        reconcile_github_session_after_transaction_error(
            &db,
            22,
            "new-controller-token",
            &snapshot,
            &store,
        )
        .await
        .unwrap();

        assert_eq!(db.active_account_id().await.unwrap(), Some(22));
        assert_eq!(
            store
                .get_secret(&secret_key_for(None, "github_token"))
                .unwrap()
                .as_deref(),
            Some("new-controller-token")
        );
    }

    #[tokio::test]
    async fn github_session_reconciliation_restores_snapshot_for_prior_or_other_state() {
        for durable_account_id in [11, 99] {
            let db = Db::controller_in_memory().await.unwrap();
            let store = InMemorySecretStore::default();
            set_active_account_id(&db, Some(durable_account_id))
                .await
                .unwrap();
            store
                .set_secret(
                    &secret_key_for(None, "github_token"),
                    "new-controller-token",
                )
                .unwrap();
            let snapshot = GitHubSessionSnapshot {
                active_account_id: Some(11),
                controller_token: Some("old-controller-token".to_string()),
            };

            let error = reconcile_github_session_after_transaction_error(
                &db,
                22,
                "new-controller-token",
                &snapshot,
                &store,
            )
            .await
            .unwrap_err();

            assert_eq!(db.active_account_id().await.unwrap(), Some(11));
            assert_eq!(
                store
                    .get_secret(&secret_key_for(None, "github_token"))
                    .unwrap()
                    .as_deref(),
                Some("old-controller-token")
            );
            assert!(!error.to_string().contains("new-controller-token"));
            assert!(!error.to_string().contains("old-controller-token"));
        }
    }

    #[tokio::test]
    async fn github_session_reconciliation_reports_generic_restoration_failure() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = RestoreFailSecretStore::new("old-controller-token");
        set_active_account_id(&db, Some(99)).await.unwrap();
        store
            .set_secret(
                &secret_key_for(None, "github_token"),
                "new-controller-token",
            )
            .unwrap();
        let snapshot = GitHubSessionSnapshot {
            active_account_id: Some(11),
            controller_token: Some("old-controller-token".to_string()),
        };

        let error = reconcile_github_session_after_transaction_error(
            &db,
            22,
            "new-controller-token",
            &snapshot,
            &store,
        )
        .await
        .unwrap_err();

        assert!(!error.to_string().contains("new-controller-token"));
        assert!(!error.to_string().contains("old-controller-token"));
        assert!(!error.to_string().contains("injected"));
    }

    #[tokio::test]
    async fn github_session_reconciliation_reports_ambiguous_state_when_query_fails() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = InMemorySecretStore::default();
        store
            .set_secret(
                &secret_key_for(None, "github_token"),
                "new-controller-token",
            )
            .unwrap();
        sqlx::query("DROP TABLE app_settings")
            .execute(db.pool())
            .await
            .unwrap();
        let snapshot = GitHubSessionSnapshot {
            active_account_id: Some(11),
            controller_token: Some("old-controller-token".to_string()),
        };

        let error = reconcile_github_session_after_transaction_error(
            &db,
            22,
            "new-controller-token",
            &snapshot,
            &store,
        )
        .await
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            "storage error: GitHub session persistence state is ambiguous"
        );
    }

    #[tokio::test]
    async fn account_identity_reconciliation_accepts_expected_durable_identity() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = InMemorySecretStore::default();
        let account_id = seed_account_identity(&db, 701, "expected-login").await;
        store
            .set_secret(&account_token_secret_key(account_id), "new-account-token")
            .unwrap();

        reconcile_account_identity_after_commit_error(
            &db,
            account_id,
            Some(701),
            "expected-login",
            "new-account-token",
            Some("old-account-token"),
            &store,
        )
        .await
        .unwrap();

        assert_eq!(
            store
                .get_secret(&account_token_secret_key(account_id))
                .unwrap()
                .as_deref(),
            Some("new-account-token")
        );
    }

    #[tokio::test]
    async fn account_identity_reconciliation_clears_plaintext_before_accepting_expected_identity() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = InMemorySecretStore::default();
        let account_id = seed_account_identity(&db, 701, "expected-login").await;
        sqlx::query("UPDATE accounts SET github_token = ?1 WHERE id = ?2")
            .bind("legacy-account-plaintext")
            .bind(account_id)
            .execute(db.pool())
            .await
            .unwrap();
        store
            .set_secret(&account_token_secret_key(account_id), "new-account-token")
            .unwrap();

        reconcile_account_identity_after_commit_error(
            &db,
            account_id,
            Some(701),
            "expected-login",
            "new-account-token",
            Some("old-account-token"),
            &store,
        )
        .await
        .unwrap();

        let sqlite_token: String =
            sqlx::query_scalar("SELECT github_token FROM accounts WHERE id = ?1")
                .bind(account_id)
                .fetch_one(db.pool())
                .await
                .unwrap();
        assert_eq!(sqlite_token, "");
        assert_eq!(
            store
                .get_secret(&account_token_secret_key(account_id))
                .unwrap()
                .as_deref(),
            Some("new-account-token")
        );
    }

    #[tokio::test]
    async fn account_identity_reconciliation_restores_secret_when_plaintext_clear_fails() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = InMemorySecretStore::default();
        let account_id = seed_account_identity(&db, 701, "expected-login").await;
        sqlx::query("UPDATE accounts SET github_token = ?1 WHERE id = ?2")
            .bind("legacy-account-plaintext")
            .bind(account_id)
            .execute(db.pool())
            .await
            .unwrap();
        sqlx::query(
            r#"CREATE TRIGGER fail_plaintext_clear
            BEFORE UPDATE OF github_token ON accounts
            WHEN NEW.github_token = ''
            BEGIN SELECT RAISE(ABORT, 'injected'); END"#,
        )
        .execute(db.pool())
        .await
        .unwrap();
        store
            .set_secret(&account_token_secret_key(account_id), "new-account-token")
            .unwrap();

        let error = reconcile_account_identity_after_commit_error(
            &db,
            account_id,
            Some(701),
            "expected-login",
            "new-account-token",
            Some("old-account-token"),
            &store,
        )
        .await
        .unwrap_err();

        assert_eq!(
            store
                .get_secret(&account_token_secret_key(account_id))
                .unwrap()
                .as_deref(),
            Some("old-account-token")
        );
        assert!(!error.to_string().contains("new-account-token"));
        assert!(!error.to_string().contains("old-account-token"));
        assert!(!error.to_string().contains("legacy-account-plaintext"));
        assert!(!error.to_string().contains("injected"));
    }

    #[tokio::test]
    async fn account_identity_reconciliation_restores_secret_for_nonexpected_identity() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = InMemorySecretStore::default();
        let account_id = seed_account_identity(&db, 701, "prior-login").await;
        store
            .set_secret(&account_token_secret_key(account_id), "new-account-token")
            .unwrap();

        let error = reconcile_account_identity_after_commit_error(
            &db,
            account_id,
            Some(702),
            "expected-login",
            "new-account-token",
            Some("old-account-token"),
            &store,
        )
        .await
        .unwrap_err();

        assert_eq!(
            store
                .get_secret(&account_token_secret_key(account_id))
                .unwrap()
                .as_deref(),
            Some("old-account-token")
        );
        assert!(!error.to_string().contains("new-account-token"));
        assert!(!error.to_string().contains("old-account-token"));
    }

    #[tokio::test]
    async fn account_identity_reconciliation_reports_generic_restoration_failure() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = RestoreFailSecretStore::new("old-account-token");
        let account_id = seed_account_identity(&db, 701, "prior-login").await;
        store
            .set_secret(&account_token_secret_key(account_id), "new-account-token")
            .unwrap();

        let error = reconcile_account_identity_after_commit_error(
            &db,
            account_id,
            Some(702),
            "expected-login",
            "new-account-token",
            Some("old-account-token"),
            &store,
        )
        .await
        .unwrap_err();

        assert!(!error.to_string().contains("new-account-token"));
        assert!(!error.to_string().contains("old-account-token"));
        assert!(!error.to_string().contains("injected"));
    }

    #[tokio::test]
    async fn account_identity_reconciliation_keeps_new_token_when_query_fails() {
        let db = Db::controller_in_memory().await.unwrap();
        let store = InMemorySecretStore::default();
        store
            .set_secret(&account_token_secret_key(7), "new-account-token")
            .unwrap();
        sqlx::query("DROP TABLE accounts")
            .execute(db.pool())
            .await
            .unwrap();

        let error = reconcile_account_identity_after_commit_error(
            &db,
            7,
            Some(701),
            "expected-login",
            "new-account-token",
            Some("old-account-token"),
            &store,
        )
        .await
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            "storage error: account identity persistence state is ambiguous"
        );
        assert_eq!(
            store
                .get_secret(&account_token_secret_key(7))
                .unwrap()
                .as_deref(),
            Some("new-account-token")
        );
    }
}
