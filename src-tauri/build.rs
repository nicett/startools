use std::{collections::HashMap, env, fs, path::PathBuf};

#[path = "build_support/github_oauth_env.rs"]
mod github_oauth_env;

const CLIENT_ID_ENV: &str = "STARTOOLS_GITHUB_CLIENT_ID";
const CLIENT_SECRET_ENV: &str = "STARTOOLS_GITHUB_CLIENT_SECRET";

fn main() {
    println!("cargo:rerun-if-env-changed={CLIENT_ID_ENV}");
    println!("cargo:rerun-if-env-changed={CLIENT_SECRET_ENV}");
    println!("cargo:rerun-if-changed=../.env");

    let dotenv = load_repository_dotenv();
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_owned());
    let credentials = github_oauth_env::resolve_credentials(
        env::var(CLIENT_ID_ENV).ok().as_deref(),
        env::var(CLIENT_SECRET_ENV).ok().as_deref(),
        dotenv.get(CLIENT_ID_ENV).map(String::as_str),
        dotenv.get(CLIENT_SECRET_ENV).map(String::as_str),
        &profile,
    )
    .unwrap_or_else(|error| panic!("{error}"));

    let generated = github_oauth_env::render_generated_module(credentials.as_ref());
    let output_path = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is required"))
        .join("github_oauth_config.rs");
    fs::write(output_path, generated)
        .unwrap_or_else(|_| panic!("failed to write generated GitHub OAuth config"));

    tauri_build::build();
}

fn load_repository_dotenv() -> HashMap<String, String> {
    let path = PathBuf::from("../.env");
    if !path.exists() {
        return HashMap::new();
    }

    let entries =
        dotenvy::from_path_iter(path).unwrap_or_else(|_| panic!("repository .env is invalid"));
    entries
        .collect::<Result<HashMap<_, _>, _>>()
        .unwrap_or_else(|_| panic!("repository .env is invalid"))
}
