use std::{fmt, time::Duration};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use url::Url;

const GITHUB_CALLBACK_HOST: &str = "127.0.0.1";
const GITHUB_CALLBACK_PATH: &str = "/github/oauth/callback";
const MAX_GITHUB_CALLBACK_REQUEST_BYTES: usize = 8 * 1024;
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(300);
const READ_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) struct GitHubCallbackQuery {
    pub(super) code: Option<String>,
    pub(super) state: Option<String>,
    pub(super) error: Option<String>,
    pub(super) accept_language: Option<String>,
}

impl fmt::Debug for GitHubCallbackQuery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GitHubCallbackQuery")
            .field("code", &self.code.as_ref().map(|_| "<redacted>"))
            .field("state", &self.state.as_ref().map(|_| "<redacted>"))
            .field("error", &self.error.as_ref().map(|_| "<redacted>"))
            .field(
                "accept_language",
                &self.accept_language.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GitHubCallbackError {
    Timeout,
    Invalid,
    Io,
}

impl fmt::Display for GitHubCallbackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Timeout => "GitHub sign-in callback timed out",
            Self::Invalid => "GitHub sign-in callback was invalid",
            Self::Io => "Could not receive GitHub sign-in callback",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for GitHubCallbackError {}

pub(super) fn github_callback_url_for_port(port: u16) -> String {
    format!("http://{GITHUB_CALLBACK_HOST}:{port}{GITHUB_CALLBACK_PATH}")
}

pub(super) async fn accept_github_callback(
    listener: TcpListener,
) -> Result<(TcpStream, GitHubCallbackQuery), GitHubCallbackError> {
    accept_github_callback_with_timeouts(listener, ACCEPT_TIMEOUT, READ_TIMEOUT).await
}

async fn accept_github_callback_with_timeouts(
    listener: TcpListener,
    accept_timeout: Duration,
    read_timeout: Duration,
) -> Result<(TcpStream, GitHubCallbackQuery), GitHubCallbackError> {
    let (mut stream, _) = timeout(accept_timeout, listener.accept())
        .await
        .map_err(|_| GitHubCallbackError::Timeout)?
        .map_err(|_| GitHubCallbackError::Io)?;
    let query = read_github_callback_request(&mut stream, read_timeout).await?;
    Ok((stream, query))
}

async fn read_github_callback_request<R>(
    stream: &mut R,
    read_timeout: Duration,
) -> Result<GitHubCallbackQuery, GitHubCallbackError>
where
    R: AsyncRead + Unpin,
{
    timeout(
        read_timeout,
        read_github_callback_request_with_per_read_timeout(stream, read_timeout),
    )
    .await
    .map_err(|_| GitHubCallbackError::Timeout)?
}

async fn read_github_callback_request_with_per_read_timeout<R>(
    stream: &mut R,
    read_timeout: Duration,
) -> Result<GitHubCallbackQuery, GitHubCallbackError>
where
    R: AsyncRead + Unpin,
{
    let mut request = Vec::new();
    let mut buffer = [0_u8; MAX_GITHUB_CALLBACK_REQUEST_BYTES + 1024];

    loop {
        let read = timeout(read_timeout, stream.read(&mut buffer))
            .await
            .map_err(|_| GitHubCallbackError::Timeout)?
            .map_err(|_| GitHubCallbackError::Io)?;
        if read == 0 {
            return Err(GitHubCallbackError::Invalid);
        }

        match append_callback_chunk(&mut request, &buffer[..read])? {
            Some(header_end) => return parse_request(&request[..header_end]),
            None => continue,
        }
    }
}

fn append_callback_chunk(
    request: &mut Vec<u8>,
    chunk: &[u8],
) -> Result<Option<usize>, GitHubCallbackError> {
    let remaining = MAX_GITHUB_CALLBACK_REQUEST_BYTES
        .checked_sub(request.len())
        .ok_or(GitHubCallbackError::Invalid)?;
    let appended = chunk.len().min(remaining);
    request.extend_from_slice(&chunk[..appended]);

    if let Some(header_end) = find_header_terminator(request) {
        return Ok(Some(header_end));
    }
    if chunk.len() > remaining || request.len() == MAX_GITHUB_CALLBACK_REQUEST_BYTES {
        return Err(GitHubCallbackError::Invalid);
    }
    Ok(None)
}

fn find_header_terminator(request: &[u8]) -> Option<usize> {
    request
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|position| position + 4)
}

fn parse_request(request: &[u8]) -> Result<GitHubCallbackQuery, GitHubCallbackError> {
    let request = std::str::from_utf8(request).map_err(|_| GitHubCallbackError::Invalid)?;
    let mut lines = request.split("\r\n");
    let request_line = lines.next().ok_or(GitHubCallbackError::Invalid)?;
    let mut parts = request_line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(GitHubCallbackError::Invalid);
    };
    if method != "GET" || version != "HTTP/1.1" {
        return Err(GitHubCallbackError::Invalid);
    }
    if target.contains('#') {
        return Err(GitHubCallbackError::Invalid);
    }
    let raw_path = target.split_once('?').map_or(target, |(path, _)| path);
    if raw_path != GITHUB_CALLBACK_PATH {
        return Err(GitHubCallbackError::Invalid);
    }

    let base = Url::parse(&format!("http://{GITHUB_CALLBACK_HOST}/"))
        .expect("loopback callback base URL is valid");
    let target = base
        .join(target)
        .map_err(|_| GitHubCallbackError::Invalid)?;
    if target.scheme() != "http"
        || target.host_str() != Some(GITHUB_CALLBACK_HOST)
        || target.port().is_some()
        || target.path() != GITHUB_CALLBACK_PATH
    {
        return Err(GitHubCallbackError::Invalid);
    }

    let mut query = GitHubCallbackQuery {
        code: None,
        state: None,
        error: None,
        accept_language: None,
    };
    for (name, value) in target.query_pairs() {
        match name.as_ref() {
            "code" => set_unique_query_value(&mut query.code, value.into_owned())?,
            "state" => set_unique_query_value(&mut query.state, value.into_owned())?,
            "error" => set_unique_query_value(&mut query.error, value.into_owned())?,
            _ => {}
        }
    }
    for header in lines {
        if header.is_empty() {
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            return Err(GitHubCallbackError::Invalid);
        };
        if !is_http_field_name(name) {
            return Err(GitHubCallbackError::Invalid);
        }
        if name.eq_ignore_ascii_case("accept-language") && query.accept_language.is_none() {
            query.accept_language = Some(value.trim().to_owned());
        }
    }

    Ok(query)
}

fn set_unique_query_value(
    slot: &mut Option<String>,
    value: String,
) -> Result<(), GitHubCallbackError> {
    if slot.is_some() {
        return Err(GitHubCallbackError::Invalid);
    }
    *slot = Some(value);
    Ok(())
}

fn is_http_field_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(is_http_tchar)
}

fn is_http_tchar(byte: u8) -> bool {
    matches!(
        byte,
        b'!' | b'#'..=b'\'' | b'*' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'
            | b'0'..=b'9'
            | b'A'..=b'Z'
            | b'a'..=b'z'
    )
}

pub(super) async fn write_html_response(
    stream: &mut TcpStream,
    success: bool,
    accept_language: Option<&str>,
) -> Result<(), GitHubCallbackError> {
    let (status, body) = match (success, callback_locale(accept_language)) {
        (true, CallbackLocale::English) => ("200 OK", SUCCESS_EN_HTML),
        (true, CallbackLocale::Chinese) => ("200 OK", SUCCESS_ZH_HTML),
        (false, CallbackLocale::English) => ("400 Bad Request", FAILURE_EN_HTML),
        (false, CallbackLocale::Chinese) => ("400 Bad Request", FAILURE_ZH_HTML),
    };
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Security-Policy: {CONTENT_SECURITY_POLICY}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );

    stream
        .write_all(headers.as_bytes())
        .await
        .map_err(|_| GitHubCallbackError::Io)?;
    stream
        .write_all(body.as_bytes())
        .await
        .map_err(|_| GitHubCallbackError::Io)
}

#[derive(Clone, Copy)]
enum CallbackLocale {
    English,
    Chinese,
}

fn callback_locale(accept_language: Option<&str>) -> CallbackLocale {
    if accept_language.is_some_and(|language| language.to_ascii_lowercase().contains("zh")) {
        CallbackLocale::Chinese
    } else {
        CallbackLocale::English
    }
}

const SUCCESS_EN_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\"><title>GitHub sign-in</title></head><body><p>GitHub sign-in completed. You can return to StarTools.</p></body></html>";
const FAILURE_EN_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\"><title>GitHub sign-in failed</title></head><body><p>GitHub sign-in failed. You can return to StarTools.</p></body></html>";
const SUCCESS_ZH_HTML: &str = "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\"><title>GitHub \u{767b}\u{5f55}</title></head><body><p>GitHub \u{767b}\u{5f55}\u{6210}\u{529f}\u{3002}\u{4f60}\u{53ef}\u{4ee5}\u{8fd4}\u{56de} StarTools\u{3002}</p></body></html>";
const FAILURE_ZH_HTML: &str = "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\"><title>GitHub \u{767b}\u{5f55}\u{5931}\u{8d25}</title></head><body><p>GitHub \u{767b}\u{5f55}\u{5931}\u{8d25}\u{3002}\u{4f60}\u{53ef}\u{4ee5}\u{8fd4}\u{56de} StarTools\u{3002}</p></body></html>";
const CONTENT_SECURITY_POLICY: &str =
    "default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    const CODE_FIXTURE: &str = "callback-code-fixture";
    const STATE_FIXTURE: &str = "callback-state-fixture";
    const ERROR_FIXTURE: &str = "callback-error-fixture";
    const TEST_WATCHDOG: Duration = Duration::from_secs(2);

    #[test]
    fn callback_url_uses_the_requested_loopback_port() {
        let url = github_callback_url_for_port(43127);

        assert!(url == "http://127.0.0.1:43127/github/oauth/callback");
    }

    #[tokio::test]
    async fn accepts_valid_callback_and_first_language_header() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let client = tokio::spawn(async move {
            let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
            stream
                .write_all(
                    format!(
                        "GET /github/oauth/callback?code={CODE_FIXTURE}&state={STATE_FIXTURE} HTTP/1.1\r\naccept-language: zh-HK,zh;q=0.9\r\n\r\n"
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });

        let (_, query) = tokio::time::timeout(
            TEST_WATCHDOG,
            accept_github_callback_with_timeouts(
                listener,
                Duration::from_secs(1),
                Duration::from_secs(1),
            ),
        )
        .await
        .unwrap()
        .unwrap();
        tokio::time::timeout(TEST_WATCHDOG, client)
            .await
            .unwrap()
            .unwrap();

        assert!(query.code.as_deref() == Some(CODE_FIXTURE));
        assert!(query.state.as_deref() == Some(STATE_FIXTURE));
        assert!(query.error.is_none());
        assert!(query.accept_language.as_deref() == Some("zh-HK,zh;q=0.9"));
    }

    #[tokio::test]
    async fn rejects_a_non_get_method() {
        let result = parse_request(b"POST /github/oauth/callback HTTP/1.1\r\n\r\n");

        assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
    }

    #[tokio::test]
    async fn rejects_a_different_callback_path() {
        let result = parse_request(b"GET /github/oauth/other HTTP/1.1\r\n\r\n");

        assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
    }

    #[tokio::test]
    async fn rejects_non_exact_raw_callback_paths_before_url_normalization() {
        for request in [
            b"GET /github/oauth/../oauth/callback?code=secret HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github\\oauth\\callback?state=secret HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback#fragment?error=secret HTTP/1.1\r\n\r\n".as_slice(),
        ] {
            let result = parse_request(request);

            assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
        }
    }

    #[tokio::test]
    async fn rejects_duplicate_callback_query_keys_after_decoding() {
        for request in [
            b"GET /github/oauth/callback?code=one&code=two HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback?%63ode=one&code=two HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback?state=one&state=two HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback?state=one&%73tate=two HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback?error=one&error=two HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback?%65rror=one&error=two HTTP/1.1\r\n\r\n".as_slice(),
        ] {
            let result = parse_request(request);

            assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
        }
    }

    #[tokio::test]
    async fn rejects_invalid_http_header_field_names_and_obs_fold() {
        for request in [
            b"GET /github/oauth/callback HTTP/1.1\r\nAccept-Language : zh\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback HTTP/1.1\r\n: zh\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback HTTP/1.1\r\nAccept Language: zh\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback HTTP/1.1\r\nAccept@Language: zh\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback HTTP/1.1\r\nAccept-Language: zh\r\n continued\r\n\r\n"
                .as_slice(),
        ] {
            let result = parse_request(request);

            assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
        }
    }

    #[tokio::test]
    async fn rejects_malformed_target_request_line_and_utf8() {
        for request in [
            b"GET http://example.test/github/oauth/callback HTTP/1.1\r\n\r\n".as_slice(),
            b"GET github/oauth/callback HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback HTTP/1.0\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback HTTP/1.1 extra\r\n\r\n".as_slice(),
            b"GET /github/oauth/callback HTTP/1.1\r\nX-Name: \xFF\r\n\r\n".as_slice(),
        ] {
            let result = parse_request(request);
            assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
        }
    }

    #[tokio::test]
    async fn rejects_eof_before_the_header_terminator() {
        let (mut writer, mut reader) = tokio::io::duplex(1024);
        writer
            .write_all(b"GET /github/oauth/callback HTTP/1.1\r\n")
            .await
            .unwrap();
        drop(writer);

        let result = read_github_callback_request(&mut reader, Duration::from_millis(50)).await;

        assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
    }

    #[tokio::test]
    async fn rejects_an_oversized_request_when_terminator_crosses_chunks() {
        let (mut writer, mut reader) = tokio::io::duplex(MAX_GITHUB_CALLBACK_REQUEST_BYTES + 16);
        let mut request = b"GET /github/oauth/callback HTTP/1.1\r\nX-Pad: ".to_vec();
        request.resize(MAX_GITHUB_CALLBACK_REQUEST_BYTES - 1, b'a');
        request.extend_from_slice(b"\r\n\r\n");
        let writer_task = tokio::spawn(async move {
            writer
                .write_all(&request[..MAX_GITHUB_CALLBACK_REQUEST_BYTES - 1])
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(10)).await;
            writer
                .write_all(&request[MAX_GITHUB_CALLBACK_REQUEST_BYTES - 1..])
                .await
                .unwrap();
        });

        let result = read_github_callback_request(&mut reader, Duration::from_millis(100)).await;
        writer_task.await.unwrap();

        assert!(matches!(result, Err(GitHubCallbackError::Invalid)));
    }

    #[tokio::test]
    async fn accepts_a_request_at_the_byte_limit_when_terminator_crosses_chunks() {
        let (mut writer, mut reader) = tokio::io::duplex(MAX_GITHUB_CALLBACK_REQUEST_BYTES + 16);
        let mut request = b"GET /github/oauth/callback HTTP/1.1\r\nX-Pad: ".to_vec();
        request.resize(MAX_GITHUB_CALLBACK_REQUEST_BYTES - 4, b'a');
        request.extend_from_slice(b"\r\n\r\n");
        let writer_task = tokio::spawn(async move {
            writer
                .write_all(&request[..MAX_GITHUB_CALLBACK_REQUEST_BYTES - 1])
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(10)).await;
            writer
                .write_all(&request[MAX_GITHUB_CALLBACK_REQUEST_BYTES - 1..])
                .await
                .unwrap();
        });

        let result = read_github_callback_request(&mut reader, Duration::from_millis(100)).await;
        writer_task.await.unwrap();

        assert!(result.is_ok());
    }

    #[test]
    fn appending_a_header_at_the_limit_never_exceeds_the_request_limit() {
        let mut request = callback_header_at_limit();
        request.truncate(MAX_GITHUB_CALLBACK_REQUEST_BYTES - 4);

        let header_end = append_callback_chunk(&mut request, b"\r\n\r\nignored")
            .unwrap()
            .unwrap();

        assert!(header_end == MAX_GITHUB_CALLBACK_REQUEST_BYTES);
        assert!(request.len() == MAX_GITHUB_CALLBACK_REQUEST_BYTES);
    }

    #[tokio::test]
    async fn accepts_a_max_sized_header_with_trailing_bytes_over_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mut request = callback_header_at_limit();
        request.extend_from_slice(b"ignored");
        let client = tokio::spawn(async move {
            let mut stream =
                tokio::time::timeout(TEST_WATCHDOG, tokio::net::TcpStream::connect(address))
                    .await
                    .unwrap()
                    .unwrap();
            tokio::time::timeout(TEST_WATCHDOG, stream.write_all(&request))
                .await
                .unwrap()
                .unwrap();
        });

        let (_, query) = tokio::time::timeout(TEST_WATCHDOG, accept_github_callback(listener))
            .await
            .unwrap()
            .unwrap();
        tokio::time::timeout(TEST_WATCHDOG, client)
            .await
            .unwrap()
            .unwrap();

        assert!(query.code.as_deref() == Some("one"));
    }

    fn callback_header_at_limit() -> Vec<u8> {
        let mut request = b"GET /github/oauth/callback?code=one HTTP/1.1\r\nX-Pad: ".to_vec();
        request.resize(MAX_GITHUB_CALLBACK_REQUEST_BYTES - 4, b'a');
        request.extend_from_slice(b"\r\n\r\n");

        assert!(request.len() == MAX_GITHUB_CALLBACK_REQUEST_BYTES);
        request
    }

    #[tokio::test]
    async fn read_timeout_is_bounded_by_the_supplied_timeout() {
        let (_writer, mut reader) = tokio::io::duplex(1024);
        let result = tokio::time::timeout(
            Duration::from_secs(1),
            read_github_callback_request(&mut reader, Duration::from_millis(20)),
        )
        .await;

        assert!(matches!(result, Ok(Err(GitHubCallbackError::Timeout))));
    }

    #[tokio::test]
    async fn html_responses_are_localized_bounded_and_do_not_reflect_callback_values() {
        for (success, language, expected_status, expected_text) in [
            (
                true,
                Some("zh-CN"),
                "200 OK",
                "GitHub \u{767b}\u{5f55}\u{6210}\u{529f}",
            ),
            (
                false,
                Some("zh-CN"),
                "400 Bad Request",
                "GitHub \u{767b}\u{5f55}\u{5931}\u{8d25}",
            ),
            (true, Some("en-US"), "200 OK", "GitHub sign-in completed"),
            (
                false,
                Some("en-US"),
                "400 Bad Request",
                "GitHub sign-in failed",
            ),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let client = tokio::spawn(async move {
                let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
                let mut response = Vec::new();
                tokio::time::timeout(TEST_WATCHDOG, stream.read_to_end(&mut response))
                    .await
                    .unwrap()
                    .unwrap();
                response
            });
            let (mut server, _) = tokio::time::timeout(TEST_WATCHDOG, listener.accept())
                .await
                .unwrap()
                .unwrap();

            tokio::time::timeout(
                TEST_WATCHDOG,
                write_html_response(&mut server, success, language),
            )
            .await
            .unwrap()
            .unwrap();
            drop(server);
            let response = tokio::time::timeout(TEST_WATCHDOG, client)
                .await
                .unwrap()
                .unwrap();
            let response = String::from_utf8(response).unwrap();
            let (headers, body) = response.split_once("\r\n\r\n").unwrap();
            let length = headers
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();

            assert!(headers.contains(expected_status));
            assert!(headers.contains("Content-Type: text/html; charset=utf-8"));
            assert!(headers.contains("Content-Security-Policy: default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"));
            assert!(headers.contains("Connection: close"));
            assert!(body.contains(expected_text));
            assert!(body.contains("Content-Security-Policy"));
            assert!(length == body.len());
            assert!(!body.contains(CODE_FIXTURE));
            assert!(!body.contains(STATE_FIXTURE));
            assert!(!body.contains(ERROR_FIXTURE));
        }
    }

    #[test]
    fn callback_errors_and_query_debug_output_do_not_reveal_fixtures() {
        let query = GitHubCallbackQuery {
            code: Some(CODE_FIXTURE.to_owned()),
            state: Some(STATE_FIXTURE.to_owned()),
            error: Some(ERROR_FIXTURE.to_owned()),
            accept_language: Some("en-US".to_owned()),
        };
        let output = format!(
            "{:?} {:?} {:?} {:?}",
            GitHubCallbackError::Timeout,
            GitHubCallbackError::Invalid,
            GitHubCallbackError::Io,
            query
        );

        assert!(format!("{}", GitHubCallbackError::Timeout) == "GitHub sign-in callback timed out");
        assert!(
            format!("{}", GitHubCallbackError::Invalid) == "GitHub sign-in callback was invalid"
        );
        assert!(
            format!("{}", GitHubCallbackError::Io) == "Could not receive GitHub sign-in callback"
        );
        assert!(!output.contains(CODE_FIXTURE));
        assert!(!output.contains(STATE_FIXTURE));
        assert!(!output.contains(ERROR_FIXTURE));
    }
}
