use std::{path::Path, sync::Arc};

use crate::{
    ai::{rig_chat_config_from_settings, RigChatConfig, RigRepoAnalyzer},
    app_state::AppState,
    error::{AppError, AppResult},
    search::{
        ai_finder::run_ai_finder_payload_for_account,
        build_vector_store_from_embedding_model_with_local_embedding_data_dir, VectorStore,
    },
    storage::{AppSettings, Db},
};

use super::{
    state_access::mounted_account,
    vector_index_payload::{
        active_embedding_key_from_settings, embedding_search_payload_for_settings,
    },
    AiFinderInput, AiFinderPayload, ChatTestPayload, SearchResultPayload,
};

pub async fn run_ai_finder_command_payload_for_state(
    state: &AppState,
    input: AiFinderInput,
) -> AppResult<AiFinderPayload> {
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let Some(settings_ref) = settings.as_ref() else {
        return Err(AppError::Config(
            "AI search is unavailable: no_active_embedding_model".to_string(),
        ));
    };
    let readiness = embedding_search_payload_for_settings(
        Some(&account.db),
        settings_ref,
        Some(&state.local_embedding_data_dir()),
    )
    .await?;
    if !readiness.active_search_available {
        let reason = readiness
            .search_unavailable_reason
            .unwrap_or_else(|| "active_index_unavailable".to_string());
        return Err(AppError::Config(format!(
            "AI search is unavailable: {reason}"
        )));
    }
    run_ai_finder_command_payload(
        &account.db,
        account.account_id,
        &account.vector_db_path,
        &state.local_embedding_data_dir(),
        settings,
        input,
    )
    .await
}

pub async fn semantic_search_payloads(query: &str) -> AppResult<Vec<SearchResultPayload>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }

    Ok(vec![])
}

pub async fn semantic_search_payloads_for_state(
    state: &AppState,
    query: &str,
) -> AppResult<Vec<SearchResultPayload>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }

    let finder = run_ai_finder_command_payload_for_state(
        state,
        AiFinderInput {
            query: query.to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await?;

    Ok(finder
        .candidates
        .into_iter()
        .map(|candidate| SearchResultPayload {
            entity_type: "repository".to_string(),
            entity_id: candidate.id,
            title: candidate.full_name,
            summary: candidate
                .ai_summary_snippet
                .unwrap_or(candidate.primary_reason),
            match_source: "repo_analysis_summary".to_string(),
            score: Some((candidate.score as f32 / 100.0).clamp(0.0, 1.0)),
        })
        .collect())
}

async fn chat_config_from_state(state: &AppState) -> AppResult<RigChatConfig> {
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?
        .ok_or_else(|| AppError::Config("AI settings are not configured".to_string()))?;
    rig_chat_config_from_settings(&settings)
}

async fn vector_store_from_active_settings(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
    local_embedding_data_dir: &Path,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    let Some((provider, model)) = active_embedding_key_from_settings(settings) else {
        return Ok(None);
    };
    let embedding_base_url = settings.and_then(|settings| {
        settings
            .embedding_base_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    });
    let embedding_api_key = settings.and_then(|settings| {
        settings
            .embedding_api_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    });

    build_vector_store_from_embedding_model_with_local_embedding_data_dir(
        &provider,
        &model,
        embedding_base_url,
        embedding_api_key,
        vector_db_path,
        local_embedding_data_dir,
    )
    .await
}

async fn run_ai_finder_command_payload(
    db: &Db,
    account_id: i64,
    vector_db_path: &str,
    local_embedding_data_dir: &Path,
    settings: Option<AppSettings>,
    input: AiFinderInput,
) -> AppResult<AiFinderPayload> {
    let vector_store = vector_store_from_active_settings(
        settings.as_ref(),
        vector_db_path,
        local_embedding_data_dir,
    )
    .await?;

    if let Some(vector_store) = vector_store.as_ref() {
        run_ai_finder_payload_for_account(db, account_id, input, Some(vector_store.as_ref())).await
    } else {
        run_ai_finder_payload_for_account(db, account_id, input, None).await
    }
}

pub(super) async fn test_chat_model_payload(state: &AppState) -> AppResult<ChatTestPayload> {
    let config = chat_config_from_state(state).await?;
    let analyzer = RigRepoAnalyzer::new(config.clone());
    let message = analyzer.test_chat().await?;
    Ok(ChatTestPayload {
        provider: config.provider,
        model: config.model,
        message,
    })
}
