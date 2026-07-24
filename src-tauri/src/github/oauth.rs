use reqwest::header::ACCEPT;
use serde::Deserialize;
use url::Url;

use crate::http_client::{DEFAULT_CONNECT_TIMEOUT, OAUTH_REQUEST_TIMEOUT};

use super::{
    GitHubAccessToken, GitHubDeviceCode, GitHubDeviceFlowError, GitHubDeviceFlowErrorKind,
    GitHubDeviceTokenPoll,
};

const DEFAULT_DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const DEFAULT_ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const MAX_OAUTH_RESPONSE_BYTES: usize = 64 * 1024;

const TRANSPORT_MESSAGE: &str = "Could not connect to GitHub";
const HTTP_MESSAGE: &str = "GitHub returned an unsuccessful response";
const RESPONSE_TOO_LARGE_MESSAGE: &str = "GitHub returned an oversized response";
const MALFORMED_RESPONSE_MESSAGE: &str = "GitHub returned an invalid response";

#[derive(Debug, Clone)]
pub struct GitHubOAuthClient {
    client_id: String,
    device_code_url: Url,
    access_token_url: Url,
    http: reqwest::Client,
}

#[derive(Deserialize)]
struct GitHubDeviceCodeWireResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    #[serde(default = "default_device_poll_interval")]
    interval: u64,
}

#[derive(Deserialize)]
struct GitHubDeviceTokenWireResponse {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    token_type: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

impl GitHubOAuthClient {
    pub fn new(client_id: String) -> Self {
        Self::with_endpoint_urls(
            client_id,
            Url::parse(DEFAULT_DEVICE_CODE_URL).expect("default GitHub device-code URL is valid"),
            Url::parse(DEFAULT_ACCESS_TOKEN_URL).expect("default GitHub access-token URL is valid"),
        )
    }

    #[doc(hidden)]
    pub fn with_endpoint_urls(
        client_id: String,
        device_code_url: Url,
        access_token_url: Url,
    ) -> Self {
        Self {
            client_id,
            device_code_url,
            access_token_url,
            http: oauth_http_client(),
        }
    }

    pub fn device_code_request(&self) -> Result<reqwest::Request, GitHubDeviceFlowError> {
        self.http
            .post(self.device_code_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("scope", "read:user user:email"),
            ])
            .build()
            .map_err(|_| transport_error())
    }

    pub fn token_poll_request(
        &self,
        device_code: &str,
    ) -> Result<reqwest::Request, GitHubDeviceFlowError> {
        self.http
            .post(self.access_token_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("device_code", device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .build()
            .map_err(|_| transport_error())
    }

    pub async fn request_device_code(&self) -> Result<GitHubDeviceCode, GitHubDeviceFlowError> {
        let response = self
            .http
            .execute(self.device_code_request()?)
            .await
            .map_err(|_| transport_error())?;
        let body = read_success_response(response).await?;
        let wire_response = serde_json::from_slice::<GitHubDeviceCodeWireResponse>(&body)
            .map_err(|_| malformed_response_error())?;
        let Some(device_code) = trimmed_nonempty(&wire_response.device_code) else {
            return Err(malformed_response_error());
        };
        let Some(user_code) = trimmed_nonempty(&wire_response.user_code) else {
            return Err(malformed_response_error());
        };
        let Some(verification_uri) = trimmed_nonempty(&wire_response.verification_uri) else {
            return Err(malformed_response_error());
        };
        if wire_response.expires_in == 0 || wire_response.interval == 0 {
            return Err(malformed_response_error());
        }

        Ok(GitHubDeviceCode {
            device_code: device_code.to_string(),
            user_code: user_code.to_string(),
            verification_uri: verification_uri.to_string(),
            expires_in: wire_response.expires_in,
            interval: wire_response.interval,
        })
    }

    pub async fn poll_access_token(
        &self,
        device_code: &str,
    ) -> Result<GitHubDeviceTokenPoll, GitHubDeviceFlowError> {
        let response = self
            .http
            .execute(self.token_poll_request(device_code)?)
            .await
            .map_err(|_| transport_error())?;
        let body = read_success_response(response).await?;
        let wire_response = serde_json::from_slice::<GitHubDeviceTokenWireResponse>(&body)
            .map_err(|_| malformed_response_error())?;

        if let Some(error) = wire_response.error {
            if wire_response.access_token.is_some()
                || wire_response.token_type.is_some()
                || wire_response.scope.is_some()
            {
                return Err(malformed_response_error());
            }
            return map_oauth_error(&error);
        }

        let access_token = trimmed_required(wire_response.access_token)?;
        let token_type = trimmed_required(wire_response.token_type)?;
        let scope = trimmed_required(wire_response.scope)?;
        if !token_type.eq_ignore_ascii_case("bearer") {
            return Err(malformed_response_error());
        }

        Ok(GitHubDeviceTokenPoll::Authorized(GitHubAccessToken {
            access_token,
            token_type,
            scope,
        }))
    }
}

async fn read_success_response(
    mut response: reqwest::Response,
) -> Result<Vec<u8>, GitHubDeviceFlowError> {
    if !response.status().is_success() {
        return Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::Http,
            HTTP_MESSAGE,
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_OAUTH_RESPONSE_BYTES as u64)
    {
        return Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::ResponseTooLarge,
            RESPONSE_TOO_LARGE_MESSAGE,
        ));
    }

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| transport_error())? {
        if chunk.len() > MAX_OAUTH_RESPONSE_BYTES.saturating_sub(body.len()) {
            return Err(GitHubDeviceFlowError::new(
                GitHubDeviceFlowErrorKind::ResponseTooLarge,
                RESPONSE_TOO_LARGE_MESSAGE,
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn map_oauth_error(error: &str) -> Result<GitHubDeviceTokenPoll, GitHubDeviceFlowError> {
    match error {
        "authorization_pending" => Ok(GitHubDeviceTokenPoll::Pending),
        "slow_down" => Ok(GitHubDeviceTokenPoll::SlowDown),
        "expired_token" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::Expired,
            "GitHub device authorization expired",
        )),
        "access_denied" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::AccessDenied,
            "GitHub device authorization was denied",
        )),
        "device_flow_disabled" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::DeviceFlowDisabled,
            "GitHub Device Flow is disabled for this OAuth application",
        )),
        "incorrect_client_credentials" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::InvalidClient,
            "GitHub OAuth client ID is invalid",
        )),
        "incorrect_device_code" => Err(GitHubDeviceFlowError::new(
            GitHubDeviceFlowErrorKind::Expired,
            "GitHub device authorization code is invalid or expired",
        )),
        _ => Err(malformed_response_error()),
    }
}

fn oauth_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
        .timeout(OAUTH_REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("bounded GitHub OAuth HTTP client configuration is valid")
}

fn transport_error() -> GitHubDeviceFlowError {
    GitHubDeviceFlowError::new(GitHubDeviceFlowErrorKind::Transport, TRANSPORT_MESSAGE)
}

fn malformed_response_error() -> GitHubDeviceFlowError {
    GitHubDeviceFlowError::new(
        GitHubDeviceFlowErrorKind::MalformedResponse,
        MALFORMED_RESPONSE_MESSAGE,
    )
}

fn default_device_poll_interval() -> u64 {
    5
}

fn trimmed_nonempty(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

fn trimmed_required(value: Option<String>) -> Result<String, GitHubDeviceFlowError> {
    let value = value.ok_or_else(malformed_response_error)?;
    trimmed_nonempty(&value)
        .map(ToOwned::to_owned)
        .ok_or_else(malformed_response_error)
}
