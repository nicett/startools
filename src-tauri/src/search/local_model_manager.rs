use std::fs;
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::search::fastembed_store::{
    fastembed_model_blobs_dir, fastembed_model_cache_dir, install_fastembed_model,
};
use crate::search::local_model_catalog::load_local_model_catalog;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportedLocalModel {
    pub id: String,
    pub label: String,
    pub recommended: bool,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalModelInstallStatus {
    pub id: String,
    pub installed: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

pub async fn supported_local_models_for_app_data_dir(
    app_data_dir: &Path,
) -> AppResult<Vec<SupportedLocalModel>> {
    Ok(load_local_model_catalog(app_data_dir)
        .await?
        .models
        .into_iter()
        .map(|model| SupportedLocalModel {
            id: model.id,
            label: model.label,
            recommended: model.recommended,
            total_bytes: model.total_bytes,
        })
        .collect())
}

pub async fn local_model_statuses_for_app_data_dir(
    app_data_dir: &Path,
    cache_dir: &Path,
) -> AppResult<Vec<LocalModelInstallStatus>> {
    let supported_models = supported_local_models_for_app_data_dir(app_data_dir).await?;
    let cache_dir = cache_dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        local_model_statuses_for_supported_models(&cache_dir, &supported_models)
    })
    .await
    .map_err(|err| AppError::Search(format!("join local model status task: {err}")))?
}

pub async fn install_local_model(
    model_id: &str,
    app_data_dir: &Path,
    cache_dir: &Path,
) -> AppResult<()> {
    let model_id = model_id.trim().to_string();
    ensure_runtime_catalog_model_supported(app_data_dir, &model_id).await?;
    let cache_dir = cache_dir.to_path_buf();

    tokio::task::spawn_blocking(move || run_fastembed_installer(&model_id, &cache_dir))
        .await
        .map_err(|err| AppError::Search(format!("run local model install task: {err}")))?
}

pub async fn delete_local_model_cache_for_app_data_dir(
    model_id: &str,
    app_data_dir: &Path,
    cache_dir: &Path,
) -> AppResult<()> {
    let model_id = model_id.trim();
    ensure_runtime_catalog_model_supported(app_data_dir, model_id).await?;

    let model_dir = fastembed_model_cache_dir(cache_dir, model_id);
    tokio::task::spawn_blocking(move || {
        if model_dir.exists() {
            fs::remove_dir_all(&model_dir).map_err(|err| {
                AppError::Search(format!(
                    "remove model cache '{}': {err}",
                    model_dir.display()
                ))
            })?;
        }

        Ok(())
    })
    .await
    .map_err(|err| AppError::Search(format!("join local model deletion task: {err}")))?
}

fn local_model_statuses_for_supported_models(
    cache_dir: &Path,
    supported_models: &[SupportedLocalModel],
) -> AppResult<Vec<LocalModelInstallStatus>> {
    supported_models
        .iter()
        .map(|model| {
            let blobs_dir = fastembed_model_blobs_dir(cache_dir, &model.id);
            let model_dir = fastembed_model_cache_dir(cache_dir, &model.id);
            let blob_bytes = cache_dir_size_bytes(&blobs_dir)?;
            let snapshot_bytes = model_snapshot_size_bytes(&model_dir)?;
            let installed = model_snapshot_contains_artifact(&model_dir)?;
            let downloaded_bytes = if blob_bytes > 0 {
                blob_bytes
            } else {
                snapshot_bytes
            };
            Ok(LocalModelInstallStatus {
                id: model.id.clone(),
                installed,
                downloaded_bytes,
                total_bytes: model.total_bytes,
            })
        })
        .collect()
}

fn model_snapshot_contains_artifact(model_dir: &Path) -> AppResult<bool> {
    let snapshots_dir = model_dir.join("snapshots");
    contains_model_artifact(&snapshots_dir)
}

fn contains_model_artifact(path: &Path) -> AppResult<bool> {
    if !path.exists() {
        return Ok(false);
    }

    let metadata = fs::metadata(path).map_err(|err| {
        AppError::Search(format!(
            "read model artifact metadata '{}': {err}",
            path.display()
        ))
    })?;
    if metadata.is_file() {
        let file_name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let supported_artifact = file_name == "model.onnx"
            || file_name == "pytorch_model.bin"
            || file_name.ends_with(".safetensors");
        return Ok(supported_artifact && metadata.len() > 0);
    }

    for entry in fs::read_dir(path).map_err(|err| {
        AppError::Search(format!(
            "read model artifact directory '{}': {err}",
            path.display()
        ))
    })? {
        let entry = entry.map_err(|err| {
            AppError::Search(format!(
                "read model artifact entry '{}': {err}",
                path.display()
            ))
        })?;
        if contains_model_artifact(&entry.path())? {
            return Ok(true);
        }
    }

    Ok(false)
}

fn model_snapshot_size_bytes(model_dir: &Path) -> AppResult<u64> {
    let snapshots_dir = model_dir.join("snapshots");
    if !snapshots_dir.exists() {
        return Ok(0);
    }

    let metadata = fs::metadata(&snapshots_dir).map_err(|err| {
        AppError::Search(format!(
            "read model cache snapshots metadata '{}': {err}",
            snapshots_dir.display()
        ))
    })?;
    if !metadata.is_dir() {
        return Ok(0);
    }

    cache_dir_size_bytes(&snapshots_dir)
}

async fn ensure_runtime_catalog_model_supported(
    app_data_dir: &Path,
    model_id: &str,
) -> AppResult<()> {
    let supported_models = supported_local_models_for_app_data_dir(app_data_dir).await?;
    if supported_models
        .iter()
        .any(|candidate| candidate.id == model_id)
    {
        return Ok(());
    }

    Err(AppError::Config(format!(
        "unsupported local embedding model '{model_id}'"
    )))
}

fn cache_dir_size_bytes(path: &Path) -> AppResult<u64> {
    if !path.exists() {
        return Ok(0);
    }

    let metadata = fs::metadata(path).map_err(|err| {
        AppError::Search(format!(
            "read model cache metadata '{}': {err}",
            path.display()
        ))
    })?;
    if metadata.is_file() {
        return Ok(metadata.len());
    }

    let mut total = 0_u64;
    for entry in fs::read_dir(path).map_err(|err| {
        AppError::Search(format!(
            "read model cache blobs directory '{}': {err}",
            path.display()
        ))
    })? {
        let entry = entry.map_err(|err| {
            AppError::Search(format!(
                "read model cache blob entry '{}': {err}",
                path.display()
            ))
        })?;
        total = total.saturating_add(cache_dir_size_bytes(&entry.path())?);
    }

    Ok(total)
}

fn run_fastembed_installer(model_id: &str, cache_dir: &Path) -> AppResult<()> {
    #[cfg(test)]
    if let Some(installer) = tests::current_installer_override() {
        return installer(model_id, cache_dir);
    }

    install_fastembed_model(model_id, cache_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::{Mutex, OnceLock};

    type InstallerFn = fn(&str, &Path) -> AppResult<()>;

    fn installer_override_slot() -> &'static Mutex<Option<InstallerFn>> {
        static INSTALLER_OVERRIDE: OnceLock<Mutex<Option<InstallerFn>>> = OnceLock::new();
        INSTALLER_OVERRIDE.get_or_init(|| Mutex::new(None))
    }

    pub(super) fn current_installer_override() -> Option<InstallerFn> {
        *installer_override_slot().lock().unwrap()
    }

    fn install_local_model_with_override(
        model_id: &str,
        cache_dir: &Path,
        installer: InstallerFn,
    ) -> AppResult<()> {
        let _guard = InstallerOverrideGuard::set(installer);
        let runtime = tokio::runtime::Runtime::new()
            .map_err(|err| AppError::Search(format!("create tokio runtime for test: {err}")))?;
        runtime.block_on(install_local_model(model_id, cache_dir, cache_dir))
    }

    struct InstallerOverrideGuard;

    impl InstallerOverrideGuard {
        fn set(installer: InstallerFn) -> Self {
            *installer_override_slot().lock().unwrap() = Some(installer);
            Self
        }
    }

    impl Drop for InstallerOverrideGuard {
        fn drop(&mut self) {
            *installer_override_slot().lock().unwrap() = None;
        }
    }

    fn deterministic_test_installer(model_id: &str, cache_dir: &Path) -> AppResult<()> {
        let blobs_dir = fastembed_model_blobs_dir(cache_dir, model_id.trim());
        fs::create_dir_all(&blobs_dir).map_err(|err| {
            AppError::Search(format!(
                "create model cache directory '{}': {err}",
                blobs_dir.display()
            ))
        })?;
        fs::write(blobs_dir.join("test-blob"), [1_u8, 2, 3, 4]).map_err(|err| {
            AppError::Search(format!("seed model cache '{}': {err}", blobs_dir.display()))
        })?;
        let snapshot_dir = fastembed_model_cache_dir(cache_dir, model_id.trim())
            .join("snapshots")
            .join("test-revision");
        fs::create_dir_all(&snapshot_dir).map_err(|err| {
            AppError::Search(format!(
                "seed model snapshot directory '{}': {err}",
                snapshot_dir.display()
            ))
        })?;
        fs::write(snapshot_dir.join("model.safetensors"), [1_u8, 2, 3, 4]).map_err(|err| {
            AppError::Search(format!(
                "seed model snapshot file '{}': {err}",
                snapshot_dir.display()
            ))
        })?;

        Ok(())
    }

    #[test]
    fn install_local_model_prefetches_into_cache_dir_via_installer_path() {
        let temp = std::env::temp_dir().join(format!(
            "startools-local-model-manager-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&temp).unwrap();

        install_local_model_with_override(
            "intfloat/multilingual-e5-small",
            &temp,
            deterministic_test_installer,
        )
        .unwrap();

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let statuses = runtime
            .block_on(local_model_statuses_for_app_data_dir(&temp, &temp))
            .unwrap();
        assert!(statuses
            .iter()
            .any(|item| item.id == "intfloat/multilingual-e5-small" && item.installed));

        let _ = fs::remove_dir_all(temp);
    }
}
