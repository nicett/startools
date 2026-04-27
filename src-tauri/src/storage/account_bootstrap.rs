use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::error::{AppError, AppResult};

use super::{settings::SettingsInput, Db};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapPaths {
    pub account_sqlite_path: PathBuf,
    pub account_vector_path: PathBuf,
}

pub fn bootstrap_account_storage(
    app_data_dir: &Path,
    github_user_id: i64,
    github_login: &str,
) -> AppResult<BootstrapPaths> {
    let account_dir = app_data_dir
        .join("accounts")
        .join(github_user_id.to_string());
    let account_sqlite_path = account_dir.join("app.sqlite");
    let account_vector_path = account_dir.join("vectors");
    let legacy_sqlite_path = app_data_dir.join("startools.sqlite");
    let legacy_vector_path = app_data_dir.join("startools-search.lancedb");

    fs::create_dir_all(&account_dir).map_err(|err| {
        AppError::Storage(format!(
            "create bootstrap account directory for {github_login}/{github_user_id}: {err}"
        ))
    })?;

    move_path_if_needed(
        &legacy_sqlite_path,
        &account_sqlite_path,
        "sqlite",
        github_login,
    )?;
    move_path_if_needed(
        &legacy_vector_path,
        &account_vector_path,
        "vector store",
        github_login,
    )?;

    Ok(BootstrapPaths {
        account_sqlite_path,
        account_vector_path,
    })
}

pub async fn seed_controller_from_account_storage_if_needed(
    controller_db: &Db,
    account_sqlite_path: &Path,
    github_user_id: i64,
    github_login: &str,
) -> AppResult<bool> {
    if !account_sqlite_path.exists() {
        return Ok(false);
    }

    if controller_db.get_settings().await?.is_some()
        || controller_db
            .account_by_github_user_id(github_user_id)
            .await?
            .is_some()
    {
        return Ok(false);
    }

    let account_db = Db::connect(account_sqlite_path).await?;
    let legacy_account =
        load_legacy_account_identity(&account_db, github_user_id, github_login).await?;
    let Some((legacy_login, legacy_token)) = legacy_account else {
        return Ok(false);
    };
    let account_id = controller_db
        .upsert_account_identity(github_user_id, &legacy_login, &legacy_token)
        .await?;
    let legacy_settings = account_db.get_settings().await?;

    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: legacy_settings
                .as_ref()
                .and_then(|settings| settings.github_client_id.clone()),
            github_client_secret: legacy_settings
                .as_ref()
                .and_then(|settings| settings.github_client_secret.clone()),
            github_token: legacy_settings
                .as_ref()
                .and_then(|settings| settings.github_token.clone())
                .or(Some(legacy_token)),
            active_account_id: Some(account_id),
            chat_provider: legacy_settings
                .as_ref()
                .and_then(|settings| settings.chat_provider.clone()),
            chat_base_url: legacy_settings
                .as_ref()
                .and_then(|settings| settings.chat_base_url.clone()),
            chat_api_key: legacy_settings
                .as_ref()
                .and_then(|settings| settings.chat_api_key.clone()),
            chat_model: legacy_settings
                .as_ref()
                .and_then(|settings| settings.chat_model.clone()),
            embedding_provider: legacy_settings
                .as_ref()
                .and_then(|settings| settings.embedding_provider.clone()),
            embedding_base_url: legacy_settings
                .as_ref()
                .and_then(|settings| settings.embedding_base_url.clone()),
            embedding_api_key: legacy_settings
                .as_ref()
                .and_then(|settings| settings.embedding_api_key.clone()),
            embedding_model: legacy_settings
                .as_ref()
                .and_then(|settings| settings.embedding_model.clone()),
            active_embedding_provider: legacy_settings
                .as_ref()
                .and_then(|settings| settings.active_embedding_provider.clone()),
            active_embedding_model: legacy_settings
                .as_ref()
                .and_then(|settings| settings.active_embedding_model.clone()),
            input_price_per_million: legacy_settings
                .as_ref()
                .and_then(|settings| settings.input_price_per_million),
            output_price_per_million: legacy_settings
                .as_ref()
                .and_then(|settings| settings.output_price_per_million),
        })
        .await?;

    Ok(true)
}

async fn load_legacy_account_identity(
    db: &Db,
    github_user_id: i64,
    github_login: &str,
) -> AppResult<Option<(String, String)>> {
    let by_stable_id = sqlx::query_as::<_, (String, String)>(
        r#"SELECT github_login, github_token
        FROM accounts
        WHERE github_user_id = ?1"#,
    )
    .bind(github_user_id)
    .fetch_optional(db.pool())
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "load legacy bootstrap account by github_user_id: {err}"
        ))
    })?;

    if by_stable_id.is_some() {
        return Ok(by_stable_id);
    }

    sqlx::query_as::<_, (String, String)>(
        r#"SELECT github_login, github_token
        FROM accounts
        WHERE github_login = ?1"#,
    )
    .bind(github_login)
    .fetch_optional(db.pool())
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "load legacy bootstrap account by github_login: {err}"
        ))
    })
}

fn move_path_if_needed(
    source: &Path,
    target: &Path,
    label: &str,
    github_login: &str,
) -> AppResult<()> {
    if target.exists() || !source.exists() {
        return Ok(());
    }

    fs::rename(source, target).map_err(|err| {
        AppError::Storage(format!(
            "move legacy {label} into bootstrap account storage for {github_login}: {err}"
        ))
    })?;

    Ok(())
}
