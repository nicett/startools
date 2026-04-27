use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

pub const LOCAL_EMBEDDING_DATA_DIR_NAME: &str = "startools-data";
pub const LOCAL_EMBEDDING_CATALOG_FILENAME: &str = "local-embedding-models.json";
pub const LOCAL_EMBEDDING_CACHE_DIR_NAME: &str = "fastembed-cache";

pub fn local_embedding_data_dir_from_root(root: &Path) -> PathBuf {
    root.join(LOCAL_EMBEDDING_DATA_DIR_NAME)
}

pub fn local_embedding_catalog_path_from_data_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(LOCAL_EMBEDDING_CATALOG_FILENAME)
}

pub fn local_embedding_cache_dir_from_data_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(LOCAL_EMBEDDING_CACHE_DIR_NAME)
}

pub fn local_embedding_data_dir() -> AppResult<PathBuf> {
    Ok(local_embedding_data_dir_from_root(&installation_root()?))
}

pub fn local_embedding_catalog_path() -> AppResult<PathBuf> {
    Ok(local_embedding_catalog_path_from_data_dir(
        &local_embedding_data_dir()?,
    ))
}

pub fn local_embedding_cache_dir() -> AppResult<PathBuf> {
    Ok(local_embedding_cache_dir_from_data_dir(
        &local_embedding_data_dir()?,
    ))
}

fn installation_root() -> AppResult<PathBuf> {
    if let Some(root) = project_root_from_current_dir()? {
        return Ok(root);
    }

    let exe_path = std::env::current_exe()
        .map_err(|err| AppError::Config(format!("resolve executable path: {err}")))?;
    exe_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .ok_or_else(|| AppError::Config("Unable to resolve installation directory".to_string()))
}

fn project_root_from_current_dir() -> AppResult<Option<PathBuf>> {
    let current_dir = std::env::current_dir()
        .map_err(|err| AppError::Config(format!("resolve current directory: {err}")))?;

    if looks_like_project_root(&current_dir) {
        return Ok(Some(current_dir));
    }

    if current_dir
        .file_name()
        .is_some_and(|name| name == "src-tauri")
    {
        if let Some(parent) = current_dir.parent() {
            if looks_like_project_root(parent) {
                return Ok(Some(parent.to_path_buf()));
            }
        }
    }

    Ok(None)
}

fn looks_like_project_root(path: &Path) -> bool {
    path.join("src-tauri").is_dir() && path.join("frontend").is_dir()
}
