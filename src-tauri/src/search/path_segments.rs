pub fn sanitize_model_path_segment(value: &str) -> String {
    let mut sanitized = String::new();
    for ch in value.trim().chars() {
        if matches!(ch, '/' | '\\') {
            sanitized.push_str("__");
        } else {
            sanitized.push(
                if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                    ch
                } else {
                    '_'
                },
            );
        }
    }

    sanitized.trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::sanitize_model_path_segment;

    #[test]
    fn sanitize_model_path_segment_preserves_safe_model_names() {
        assert_eq!(
            sanitize_model_path_segment("text-embedding_3.small"),
            "text-embedding_3.small"
        );
    }

    #[test]
    fn sanitize_model_path_segment_replaces_separators_and_unsafe_chars() {
        assert_eq!(
            sanitize_model_path_segment(" Alibaba-NLP/gte base\\v1.5 "),
            "Alibaba-NLP__gte_base__v1.5"
        );
    }
}
