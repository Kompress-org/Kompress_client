use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedSpan {
    pub path: String,
    pub start: usize,
    pub end: usize,
}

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
    render_with_spans(template, data).0
}

pub fn render_with_spans(template: &str, data: &Value) -> (String, Vec<RenderedSpan>) {
    let Ok(pattern) = regex::Regex::new(r"\{\{\s*([^{}]+?)\s*\}\}") else {
        return (template.to_string(), Vec::new());
    };

    let mut rendered = String::new();
    let mut spans = Vec::new();
    let mut template_index = 0;

    for captures in pattern.captures_iter(template) {
        let Some(match_) = captures.get(0) else {
            continue;
        };
        rendered.push_str(&template[template_index..match_.start()]);

        let path = captures
            .get(1)
            .map(|match_| match_.as_str().trim())
            .unwrap_or_default();
        let replacement = lookup_json_path(data, path)
            .map(json_value_to_text)
            .unwrap_or_default();
        let start = rendered.len();
        rendered.push_str(&replacement);
        let end = rendered.len();
        if !path.is_empty() && start < end {
            spans.push(RenderedSpan {
                path: path.to_string(),
                start,
                end,
            });
        }

        template_index = match_.end();
    }

    rendered.push_str(&template[template_index..]);
    (rendered, spans)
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
