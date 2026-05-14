use crate::storage::{AppSettings, SettingsInput};

use super::SettingsPatchInput;

fn empty_app_settings() -> AppSettings {
    AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }
}

fn patch_value<T>(patch: Option<Option<T>>, existing: Option<T>) -> Option<T> {
    match patch {
        Some(value) => value,
        None => existing,
    }
}

pub(super) fn merge_settings(existing: Option<AppSettings>, patch: SettingsInput) -> SettingsInput {
    let existing = existing.unwrap_or_else(empty_app_settings);

    SettingsInput {
        github_client_id: patch.github_client_id.or(existing.github_client_id),
        github_client_secret: patch.github_client_secret.or(existing.github_client_secret),
        github_token: patch.github_token.or(existing.github_token),
        active_account_id: patch.active_account_id.or(existing.active_account_id),
        chat_provider: patch.chat_provider.or(existing.chat_provider),
        chat_base_url: patch.chat_base_url.or(existing.chat_base_url),
        chat_api_key: patch.chat_api_key.or(existing.chat_api_key),
        chat_model: patch.chat_model.or(existing.chat_model),
        embedding_provider: patch.embedding_provider.or(existing.embedding_provider),
        embedding_base_url: patch.embedding_base_url.or(existing.embedding_base_url),
        embedding_api_key: patch.embedding_api_key.or(existing.embedding_api_key),
        embedding_model: patch.embedding_model.or(existing.embedding_model),
        active_embedding_provider: existing.active_embedding_provider,
        active_embedding_model: existing.active_embedding_model,
        input_price_per_million: patch
            .input_price_per_million
            .or(existing.input_price_per_million),
        output_price_per_million: patch
            .output_price_per_million
            .or(existing.output_price_per_million),
    }
}

pub(super) fn merge_settings_patch(
    existing: Option<AppSettings>,
    patch: SettingsPatchInput,
) -> SettingsInput {
    let existing = existing.unwrap_or_else(empty_app_settings);

    SettingsInput {
        github_client_id: patch_value(patch.github_client_id, existing.github_client_id),
        github_client_secret: patch_value(
            patch.github_client_secret,
            existing.github_client_secret,
        ),
        github_token: patch_value(patch.github_token, existing.github_token),
        active_account_id: patch_value(patch.active_account_id, existing.active_account_id),
        chat_provider: patch_value(patch.chat_provider, existing.chat_provider),
        chat_base_url: patch_value(patch.chat_base_url, existing.chat_base_url),
        chat_api_key: patch_value(patch.chat_api_key, existing.chat_api_key),
        chat_model: patch_value(patch.chat_model, existing.chat_model),
        embedding_provider: patch_value(patch.embedding_provider, existing.embedding_provider),
        embedding_base_url: patch_value(patch.embedding_base_url, existing.embedding_base_url),
        embedding_api_key: patch_value(patch.embedding_api_key, existing.embedding_api_key),
        embedding_model: patch_value(patch.embedding_model, existing.embedding_model),
        active_embedding_provider: existing.active_embedding_provider,
        active_embedding_model: existing.active_embedding_model,
        input_price_per_million: patch_value(
            patch.input_price_per_million,
            existing.input_price_per_million,
        ),
        output_price_per_million: patch_value(
            patch.output_price_per_million,
            existing.output_price_per_million,
        ),
    }
}

pub(super) fn normalize_settings_for_persist(mut input: SettingsInput) -> SettingsInput {
    if input
        .github_token
        .as_deref()
        .is_some_and(|token| token.trim().is_empty())
    {
        input.github_token = Some(String::new());
        input.active_account_id = None;
    }

    input
}

pub(super) fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}
