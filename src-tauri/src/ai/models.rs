use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct RepoAnalysisInput {
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub primary_language: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub license: Option<String>,
    pub readme_summary: Option<String>,
    pub activity_summary: Option<String>,
}

impl RepoAnalysisInput {
    pub fn to_prompt(&self) -> String {
        format!(
            "Analyze this GitHub repository and return strict JSON.\nowner: {}\nname: {}\ndescription: {}\ntopics: {}\nprimary_language: {}\nstars: {}\nforks: {}\nlicense: {}\nreadme_summary: {}\nactivity_summary: {}",
            self.owner,
            self.name,
            prompt_optional(self.description.as_deref()),
            prompt_topics(&self.topics),
            prompt_optional(self.primary_language.as_deref()),
            self.stars,
            self.forks,
            prompt_optional(self.license.as_deref()),
            prompt_optional(self.readme_summary.as_deref()),
            prompt_optional(self.activity_summary.as_deref()),
        )
    }
}

fn prompt_topics(topics: &[String]) -> String {
    let topics = topics
        .iter()
        .map(|topic| topic.trim())
        .filter(|topic| !topic.is_empty())
        .collect::<Vec<_>>();

    if topics.is_empty() {
        "MISSING".to_string()
    } else {
        topics.join(", ")
    }
}

fn prompt_optional(value: Option<&str>) -> &str {
    match value {
        Some(value) if !value.trim().is_empty() => value,
        _ => "MISSING",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoAnalysisOutput {
    pub summary: String,
    pub domains: Vec<String>,
    pub tech_stack: Vec<String>,
    pub use_cases: Vec<String>,
    pub maturity: String,
    pub maintenance_status: String,
    pub learning_value: String,
    pub quality_score: i64,
    pub activity_score: i64,
    pub risk_level: String,
    pub risk_notes: Vec<String>,
    pub adoption_suggestion: String,
    pub alternatives_or_related: Vec<String>,
    pub recommended_for: Vec<String>,
    pub not_recommended_for: Vec<String>,
}

pub fn parse_repo_analysis(value: &str) -> AppResult<RepoAnalysisOutput> {
    serde_json::from_str(value)
        .map_err(|err| AppError::Ai(format!("invalid repository analysis JSON: {err}")))
}
