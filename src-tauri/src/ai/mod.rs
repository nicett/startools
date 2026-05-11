pub mod analyzer;
pub mod models;
pub mod prompts;
pub mod rig_client;

pub use analyzer::{AiResponse, RepoAnalyzer};
pub use models::{parse_repo_analysis, RepoAnalysisInput, RepoAnalysisOutput};
pub use rig_client::{
    assistant_text, map_anthropic_usage, map_openai_usage, ollama_native_chat_url,
    rig_chat_config_from_settings, RigChatConfig, RigRepoAnalyzer,
};
