use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::{timeout, Duration},
};
use url::Url;

use crate::error::{AppError, AppResult};

pub(super) const GITHUB_CALLBACK_HOST: &str = "127.0.0.1";
pub(super) const GITHUB_CALLBACK_PATH: &str = "/github/oauth/callback";
pub(super) const GITHUB_LOGIN_TIMEOUT_SECS: u64 = 300;

#[derive(Debug, Clone)]
pub(super) struct GitHubCallbackQuery {
    pub(super) code: Option<String>,
    pub(super) state: Option<String>,
    pub(super) error: Option<String>,
    pub(super) error_description: Option<String>,
    pub(super) accept_language: Option<String>,
}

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

pub(super) fn github_callback_html(success: bool, accept_language: Option<&str>) -> &'static str {
    match (success, callback_locale(accept_language)) {
        (true, "zh-CN") => {
            "<html><body><h1>GitHub 登录完成</h1><p>可以返回 StarTools 继续操作。</p></body></html>"
        }
        (false, "zh-CN") => {
            "<html><body><h1>GitHub 登录失败</h1><p>请返回 StarTools 后重试。</p></body></html>"
        }
        (true, _) => {
            "<html><body><h1>GitHub login complete</h1><p>You can return to StarTools.</p></body></html>"
        }
        (false, _) => {
            "<html><body><h1>GitHub login failed</h1><p>Return to StarTools and try again.</p></body></html>"
        }
    }
}

pub(super) async fn accept_github_callback(
    listener: TcpListener,
) -> AppResult<(TcpStream, GitHubCallbackQuery)> {
    let (mut stream, _) = timeout(
        Duration::from_secs(GITHUB_LOGIN_TIMEOUT_SECS),
        listener.accept(),
    )
    .await
    .map_err(|_| {
        AppError::GitHub("GitHub login timed out waiting for browser callback".to_string())
    })?
    .map_err(|err| AppError::GitHub(format!("GitHub callback failed: {err}")))?;

    let mut buffer = vec![0_u8; 8192];
    let bytes_read = timeout(Duration::from_secs(10), stream.read(&mut buffer))
        .await
        .map_err(|_| {
            AppError::GitHub("GitHub callback timed out while reading request".to_string())
        })?
        .map_err(|err| AppError::GitHub(format!("GitHub callback read failed: {err}")))?;

    let request = String::from_utf8_lossy(&buffer[..bytes_read]).to_string();
    let request_line = request
        .lines()
        .next()
        .ok_or_else(|| AppError::GitHub("GitHub callback was empty".to_string()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();

    if method != "GET" {
        return Err(AppError::GitHub(
            "GitHub callback used an unsupported method".to_string(),
        ));
    }

    let url = Url::parse(&format!("http://{GITHUB_CALLBACK_HOST}{target}"))
        .map_err(|err| AppError::GitHub(format!("GitHub callback URL was invalid: {err}")))?;
    if url.path() != GITHUB_CALLBACK_PATH {
        return Err(AppError::GitHub(
            "GitHub callback path did not match".to_string(),
        ));
    }

    let callback = GitHubCallbackQuery {
        code: url
            .query_pairs()
            .find(|(key, _)| key == "code")
            .map(|(_, value)| value.to_string()),
        state: url
            .query_pairs()
            .find(|(key, _)| key == "state")
            .map(|(_, value)| value.to_string()),
        error: url
            .query_pairs()
            .find(|(key, _)| key == "error")
            .map(|(_, value)| value.to_string()),
        error_description: url
            .query_pairs()
            .find(|(key, _)| key == "error_description")
            .map(|(_, value)| value.to_string()),
        accept_language: request
            .lines()
            .skip(1)
            .take_while(|line| !line.trim().is_empty())
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("accept-language") {
                    Some(value.trim().to_string())
                } else {
                    None
                }
            }),
    };

    Ok((stream, callback))
}

pub(super) async fn write_html_response(
    stream: &mut TcpStream,
    status_code: u16,
    body: &str,
) -> AppResult<()> {
    let reason = match status_code {
        200 => "OK",
        400 => "Bad Request",
        _ => "OK",
    };
    let response = format!(
        "HTTP/1.1 {status_code} {reason}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|err| AppError::GitHub(format!("write GitHub callback response: {err}")))?;
    Ok(())
}
