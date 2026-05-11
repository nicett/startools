use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::search::fastembed_store::supported_fastembed_models;
use crate::search::local_embedding_runtime::LOCAL_EMBEDDING_CATALOG_FILENAME;

type CatalogFallbackLogger = Arc<dyn Fn(&str) + Send + Sync + 'static>;

static FALLBACK_LOGGER: OnceLock<Mutex<Option<CatalogFallbackLogger>>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModelCatalog {
    pub models: Vec<LocalModelCatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModelCatalogEntry {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub recommended: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
}

pub async fn load_local_model_catalog(app_data_dir: &Path) -> AppResult<LocalModelCatalog> {
    let catalog_path = app_data_dir.join(LOCAL_EMBEDDING_CATALOG_FILENAME);

    match tokio::fs::read_to_string(&catalog_path).await {
        Ok(contents) => match serde_json::from_str::<LocalModelCatalog>(&contents) {
            Ok(catalog) => match validate_and_normalize_local_model_catalog(catalog) {
                Ok(catalog) => Ok(catalog),
                Err(err) => {
                    emit_catalog_fallback(&catalog_path, &err.to_string());
                    Ok(default_local_model_catalog())
                }
            },
            Err(err) => {
                emit_catalog_fallback(&catalog_path, &format!("invalid JSON: {err}"));
                Ok(default_local_model_catalog())
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let catalog = default_local_model_catalog();
            if let Err(persist_err) =
                persist_default_local_model_catalog(app_data_dir, &catalog_path, &catalog).await
            {
                eprintln!(
                    "{}",
                    catalog_fallback_message(
                        &catalog_path,
                        &format!("unable to persist default catalog: {persist_err}"),
                    )
                );
            }
            Ok(catalog)
        }
        Err(err) => {
            emit_catalog_fallback(&catalog_path, &format!("unreadable file: {err}"));
            Ok(default_local_model_catalog())
        }
    }
}

pub fn set_local_model_catalog_fallback_logger(logger: Option<CatalogFallbackLogger>) {
    let slot = FALLBACK_LOGGER.get_or_init(|| Mutex::new(None));
    *slot.lock().unwrap() = logger;
}

fn validate_and_normalize_local_model_catalog(
    mut catalog: LocalModelCatalog,
) -> AppResult<LocalModelCatalog> {
    let mut seen_ids = BTreeSet::new();
    let supported_ids = supported_fastembed_models()
        .iter()
        .map(|model| model.id)
        .collect::<BTreeSet<_>>();

    for model in &mut catalog.models {
        model.id = model.id.trim().to_string();
        model.label = model.label.trim().to_string();
        if model.total_bytes == Some(0) {
            model.total_bytes = None;
        }

        if model.id.is_empty() {
            return Err(AppError::Config(
                "local model catalog contains empty model id".to_string(),
            ));
        }
        if model.label.is_empty() {
            return Err(AppError::Config(format!(
                "local model catalog contains empty label for model id '{}'",
                model.id
            )));
        }

        if !is_safe_supported_model_id(&model.id, &supported_ids) {
            let reason = if has_unsafe_model_id_shape(&model.id) {
                format!(
                    "local model catalog contains unsafe model id '{}'",
                    model.id
                )
            } else {
                format!(
                    "local model catalog contains unsupported model id '{}'",
                    model.id
                )
            };
            return Err(AppError::Config(reason));
        }

        if !seen_ids.insert(model.id.clone()) {
            return Err(AppError::Config(format!(
                "local model catalog contains duplicate model id '{}'",
                model.id
            )));
        }

        if model.total_bytes.is_none() {
            model.total_bytes = supported_fastembed_models()
                .iter()
                .find(|metadata| metadata.id == model.id)
                .and_then(|metadata| metadata.total_bytes);
        }
    }

    Ok(catalog)
}

fn is_safe_supported_model_id(model_id: &str, supported_ids: &BTreeSet<&'static str>) -> bool {
    !has_unsafe_model_id_shape(model_id) && supported_ids.contains(model_id)
}

fn has_unsafe_model_id_shape(model_id: &str) -> bool {
    model_id.contains('\\')
        || model_id.contains('\0')
        || model_id.starts_with('/')
        || model_id.ends_with('/')
        || model_id
            .split('/')
            .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
}

pub fn catalog_fallback_message(catalog_path: &Path, reason: &str) -> String {
    format!(
        "falling back to built-in local embedding model catalog at '{}': {reason}",
        catalog_path.display()
    )
}

fn emit_catalog_fallback(catalog_path: &Path, reason: &str) {
    let message = catalog_fallback_message(catalog_path, reason);
    if let Some(logger) = FALLBACK_LOGGER
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap()
        .as_ref()
        .cloned()
    {
        logger(&message);
    } else {
        eprintln!("{message}");
    }
}

fn default_local_model_catalog() -> LocalModelCatalog {
    LocalModelCatalog {
        models: supported_fastembed_models()
            .iter()
            .map(|model| LocalModelCatalogEntry {
                id: model.id.to_string(),
                label: model.label.to_string(),
                recommended: model.recommended,
                total_bytes: model.total_bytes,
            })
            .collect(),
    }
}

async fn persist_default_local_model_catalog(
    app_data_dir: &Path,
    catalog_path: &Path,
    catalog: &LocalModelCatalog,
) -> Result<(), String> {
    tokio::fs::create_dir_all(app_data_dir)
        .await
        .map_err(|err| format!("create app data dir: {err}"))?;
    let serialized = serde_json::to_vec_pretty(catalog)
        .map_err(|err| format!("serialize local model catalog: {err}"))?;
    tokio::fs::write(catalog_path, serialized)
        .await
        .map_err(|err| format!("write local model catalog: {err}"))?;
    Ok(())
}
