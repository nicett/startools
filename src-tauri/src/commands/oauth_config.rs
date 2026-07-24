use super::non_empty;

pub(super) const OFFICIAL_GITHUB_CLIENT_ID: &str = "Ov23li6lfP9lDSfpnrLW";

pub(super) fn resolve_github_client_id(embedded_override: Option<&str>) -> String {
    non_empty(embedded_override)
        .unwrap_or(OFFICIAL_GITHUB_CLIENT_ID)
        .to_string()
}

pub(super) fn embedded_github_client_id() -> String {
    resolve_github_client_id(option_env!("STARTOOLS_GITHUB_CLIENT_ID"))
}
