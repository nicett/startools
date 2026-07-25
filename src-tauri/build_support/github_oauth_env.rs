use std::fmt;

const PAIR_ERROR: &str = "GitHub OAuth Client ID and Client Secret must be configured together";
const RELEASE_ERROR: &str = "release builds require GitHub OAuth build credentials";

#[derive(Clone, PartialEq, Eq)]
pub struct OAuthBuildCredentials {
    client_id: String,
    client_secret: String,
}

impl OAuthBuildCredentials {
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
        }
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn client_secret(&self) -> &str {
        &self.client_secret
    }
}

impl fmt::Debug for OAuthBuildCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthBuildCredentials")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .finish()
    }
}

fn configured_value<'a>(environment: Option<&'a str>, dotenv: Option<&'a str>) -> Option<&'a str> {
    environment
        .and_then(non_empty)
        .or_else(|| dotenv.and_then(non_empty))
}

fn non_empty(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

pub fn resolve_credentials(
    environment_client_id: Option<&str>,
    environment_client_secret: Option<&str>,
    dotenv_client_id: Option<&str>,
    dotenv_client_secret: Option<&str>,
    profile: &str,
) -> Result<Option<OAuthBuildCredentials>, &'static str> {
    let client_id = configured_value(environment_client_id, dotenv_client_id);
    let client_secret = configured_value(environment_client_secret, dotenv_client_secret);

    match (client_id, client_secret) {
        (Some(client_id), Some(client_secret)) => {
            Ok(Some(OAuthBuildCredentials::new(client_id, client_secret)))
        }
        (None, None) if profile == "release" => Err(RELEASE_ERROR),
        (None, None) => Ok(None),
        _ => Err(PAIR_ERROR),
    }
}

pub fn render_generated_module(credentials: Option<&OAuthBuildCredentials>) -> String {
    match credentials {
        Some(credentials) => format!(
            "pub const GITHUB_CLIENT_ID: Option<&str> = Some({:?});\npub const GITHUB_CLIENT_SECRET: Option<&str> = Some({:?});\n",
            credentials.client_id(),
            credentials.client_secret(),
        ),
        None => "pub const GITHUB_CLIENT_ID: Option<&str> = None;\npub const GITHUB_CLIENT_SECRET: Option<&str> = None;\n".to_owned(),
    }
}
