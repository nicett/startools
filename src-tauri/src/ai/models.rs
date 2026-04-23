use serde::{de, Deserialize, Deserializer, Serialize};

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
    #[serde(deserialize_with = "deserialize_string_scalar")]
    pub summary: String,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub domains: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub tech_stack: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub use_cases: Vec<String>,
    #[serde(deserialize_with = "deserialize_string_scalar")]
    pub maturity: String,
    #[serde(deserialize_with = "deserialize_string_scalar")]
    pub maintenance_status: String,
    #[serde(deserialize_with = "deserialize_string_scalar")]
    pub learning_value: String,
    #[serde(deserialize_with = "deserialize_score")]
    pub quality_score: i64,
    #[serde(deserialize_with = "deserialize_score")]
    pub activity_score: i64,
    #[serde(deserialize_with = "deserialize_string_scalar")]
    pub risk_level: String,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub risk_notes: Vec<String>,
    #[serde(deserialize_with = "deserialize_string_scalar")]
    pub adoption_suggestion: String,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub alternatives_or_related: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub recommended_for: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub not_recommended_for: Vec<String>,
}

pub fn parse_repo_analysis(value: &str) -> AppResult<RepoAnalysisOutput> {
    serde_json::from_str(value)
        .map_err(|err| AppError::Ai(format!("invalid repository analysis JSON: {err}")))
}

fn deserialize_score<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let score = match value {
        serde_json::Value::Number(number) => number
            .as_f64()
            .ok_or_else(|| de::Error::custom("score number was not finite"))?,
        serde_json::Value::String(value) => {
            parse_score_string(&value).map_err(de::Error::custom)?
        }
        other => {
            return Err(de::Error::custom(format!(
                "score must be a number or numeric string, got {other}"
            )))
        }
    };

    Ok(normalize_score(score))
}

fn parse_score_string(value: &str) -> Result<f64, String> {
    let value = value.trim().trim_end_matches('%').trim();
    value
        .parse::<f64>()
        .map_err(|err| format!("invalid numeric score '{value}': {err}"))
}

fn normalize_score(score: f64) -> i64 {
    let normalized = if score.is_finite() && score > 0.0 && score <= 10.0 {
        score * 10.0
    } else {
        score
    };

    normalized.round().clamp(0.0, 100.0) as i64
}

fn deserialize_string_list<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let values = match value {
        serde_json::Value::Array(items) => items
            .into_iter()
            .filter_map(value_to_string_scalar)
            .map(Ok)
            .collect::<Result<Vec<_>, D::Error>>()?,
        scalar => value_to_string_scalar(scalar).into_iter().collect(),
    };

    Ok(values
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect())
}

fn deserialize_string_scalar<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    value_to_string_scalar(value)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| de::Error::custom("string field must be a string, number, or boolean"))
}

fn value_to_string_scalar(value: serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(value) => Some(value),
        serde_json::Value::Number(value) => Some(value.to_string()),
        serde_json::Value::Bool(value) => Some(value.to_string()),
        serde_json::Value::Null => None,
        _ => None,
    }
}
