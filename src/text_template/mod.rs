use std::path::Path;
use serde_json::Value;

pub fn target_paths(template: &str) -> Vec<String> {
    let Ok(pattern) = regex::Regex::new(r"\{\{\s*([^{}]+?)\s*\}\}") else {
        return Vec::new();
    };
    let mut paths = pattern
        .captures_iter(template)
        .filter_map(|captures| captures.get(1))
        .map(|match_| match_.as_str().trim().to_string())
        .filter(|path| !path.is_empty())
        .collect::<Vec<_>>();
    paths.sort();
    paths.dedup();
    paths
}

pub fn render(template: &str, data: &Value) -> String {
    let Ok(pattern) = regex::Regex::new(r"\{\{\s*([^{}]+?)\s*\}\}") else {
        return template.to_string();
    };
    pattern
        .replace_all(template, |captures: &regex::Captures<'_>| {
            let path = captures.get(1).map(|match_| match_.as_str().trim());
            path.and_then(|path| lookup_json_path(data, path))
                .map(json_value_to_text)
                .unwrap_or_default()
        })
        .to_string()
}

pub fn compile_file(
    template_path: &Path,
    data_json_path: &Path,
    output_path: &Path,
) -> Result<(), String> {
    let template = std::fs::read_to_string(template_path).map_err(|error| {
        format!(
            "Failed to read text template {}: {error}",
            template_path.display()
        )
    })?;
    let data_text = std::fs::read_to_string(data_json_path).map_err(|error| {
        format!(
            "Failed to read exported JSON {}: {error}",
            data_json_path.display()
        )
    })?;
    let data = serde_json::from_str::<Value>(&data_text).map_err(|error| {
        format!(
            "Failed to parse exported JSON {}: {error}",
            data_json_path.display()
        )
    })?;
    std::fs::write(output_path, render(&template, &data)).map_err(|error| {
        format!(
            "Failed to write rendered text output {}: {error}",
            output_path.display()
        )
    })
}

fn lookup_json_path<'a>(data: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.')
        .try_fold(data, |current, part| current.as_object()?.get(part))
}

fn json_value_to_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Array(_) | Value::Object(_) => value.to_string(),
    }
}
