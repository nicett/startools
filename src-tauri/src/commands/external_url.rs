use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::error::{AppError, AppResult};

pub(super) fn validate_external_url(url: &str) -> AppResult<Url> {
    let parsed =
        Url::parse(url).map_err(|err| AppError::Config(format!("Invalid external URL: {err}")))?;
    let lower_url = url.to_ascii_lowercase();
    if !lower_url.starts_with("http://") && !lower_url.starts_with("https://") {
        return Err(AppError::Config(
            "External URL must use an explicit http(s) network URL".to_string(),
        ));
    }

    match parsed.scheme() {
        "http" | "https" => {}
        scheme => Err(AppError::Config(format!(
            "Unsupported external URL scheme: {scheme}"
        )))?,
    }

    if parsed.host_str().is_none() {
        return Err(AppError::Config(
            "External URL must include a network host".to_string(),
        ));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::Config(
            "External URL must not include credentials".to_string(),
        ));
    }

    Ok(parsed)
}

pub(super) fn open_external_url_payload(app: &AppHandle, url: &str) -> AppResult<()> {
    let parsed = validate_external_url(url)?;
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|err| AppError::Config(format!("Failed to open external URL: {err}")))
}
