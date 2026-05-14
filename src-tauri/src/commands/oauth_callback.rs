pub(super) const GITHUB_CALLBACK_HOST: &str = "127.0.0.1";
pub(super) const GITHUB_CALLBACK_PATH: &str = "/github/oauth/callback";
pub(super) const GITHUB_LOGIN_TIMEOUT_SECS: u64 = 300;

pub(super) fn github_callback_url_for_port(port: u16) -> String {
    format!("http://{GITHUB_CALLBACK_HOST}:{port}{GITHUB_CALLBACK_PATH}")
}

pub(super) fn callback_locale(accept_language: Option<&str>) -> &'static str {
    if accept_language
        .unwrap_or_default()
        .to_ascii_lowercase()
        .contains("zh")
    {
        "zh-CN"
    } else {
        "en"
    }
}
