#[derive(Clone, Debug)]
pub struct PrintPreviewFormState {
    fields: Vec<PrintPreviewField>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintPreviewOutputSpan {
    pub path: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
struct PrintPreviewField {
    label: String,
    path: Vec<JsonPathSegment>,
    value: String,
    value_kind: PrintPreviewValueKind,
}

#[derive(Clone, Debug)]
enum JsonPathSegment {
    Key(String),
    Index(usize),
}

#[derive(Clone, Debug)]
enum PrintPreviewValueKind {
    Null,
    Bool,
    Number,
    String,
}

impl PrintPreviewFormState {
    fn from_json_text(data_json: &str) -> Self {
        let value = serde_json::from_str::<Value>(data_json).unwrap_or(Value::Null);
        Self::from_json(&value)
    }

    fn from_json(value: &Value) -> Self {
        let mut fields = Vec::new();
        collect_preview_fields(value, &mut Vec::new(), &mut fields);
        Self { fields }
    }

    fn to_json(&self) -> Value {
        let mut root = Value::Object(Map::new());
        for field in &self.fields {
            insert_preview_value(&mut root, &field.path, field.to_json_value());
        }
        root
    }
}

impl PrintPreviewField {
    fn to_json_value(&self) -> Value {
        match self.value_kind {
            PrintPreviewValueKind::Null => {
                if self.value.trim().is_empty() || self.value.trim().eq_ignore_ascii_case("null") {
                    Value::Null
                } else {
                    Value::String(self.value.clone())
                }
            }
            PrintPreviewValueKind::Bool => match self.value.trim().to_ascii_lowercase().as_str() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => Value::String(self.value.clone()),
            },
            PrintPreviewValueKind::Number => {
                serde_json::from_str::<serde_json::Number>(&self.value)
                    .map(Value::Number)
                    .unwrap_or_else(|_| Value::String(self.value.clone()))
            }
            PrintPreviewValueKind::String => Value::String(self.value.clone()),
        }
    }
}

impl DataProvider for PrintPreviewFormState {
    fn field_count(&self) -> usize {
        self.fields.len()
    }

    fn field_name(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map(|field| field.label.as_str())
            .unwrap_or("")
    }

    fn field_value(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map(|field| field.value.as_str())
            .unwrap_or("")
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        if let Some(field) = self.fields.get_mut(index) {
            field.value = value;
        }
    }
}

fn collect_preview_fields(
    value: &Value,
    path: &mut Vec<JsonPathSegment>,
    fields: &mut Vec<PrintPreviewField>,
) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                path.push(JsonPathSegment::Key(key.clone()));
                collect_preview_fields(value, path, fields);
                path.pop();
            }
        }
        Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                path.push(JsonPathSegment::Index(index));
                collect_preview_fields(value, path, fields);
                path.pop();
            }
        }
        Value::Null => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: String::new(),
            value_kind: PrintPreviewValueKind::Null,
        }),
        Value::Bool(value) => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: value.to_string(),
            value_kind: PrintPreviewValueKind::Bool,
        }),
        Value::Number(value) => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: value.to_string(),
            value_kind: PrintPreviewValueKind::Number,
        }),
        Value::String(value) => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: value.clone(),
            value_kind: PrintPreviewValueKind::String,
        }),
    }
}

fn preview_path_label(path: &[JsonPathSegment]) -> String {
    let mut label = String::new();
    for segment in path {
        match segment {
            JsonPathSegment::Key(key) => {
                if !label.is_empty() {
                    label.push('.');
                }
                label.push_str(key);
            }
            JsonPathSegment::Index(index) => {
                label.push('[');
                label.push_str(&index.to_string());
                label.push(']');
            }
        }
    }
    if label.is_empty() {
        "value".to_string()
    } else {
        label
    }
}

fn insert_preview_value(root: &mut Value, path: &[JsonPathSegment], value: Value) {
    if path.is_empty() {
        *root = value;
        return;
    }

    let mut current = root;
    for (index, segment) in path.iter().enumerate() {
        let is_last = index + 1 == path.len();
        match segment {
            JsonPathSegment::Key(key) => {
                if !current.is_object() {
                    *current = Value::Object(Map::new());
                }
                let object = current.as_object_mut().unwrap_or_else(|| unreachable!());
                if is_last {
                    object.insert(key.clone(), value);
                    return;
                }
                let next_is_array = matches!(path.get(index + 1), Some(JsonPathSegment::Index(_)));
                current = object.entry(key.clone()).or_insert_with(|| {
                    if next_is_array {
                        Value::Array(Vec::new())
                    } else {
                        Value::Object(Map::new())
                    }
                });
            }
            JsonPathSegment::Index(array_index) => {
                if !current.is_array() {
                    *current = Value::Array(Vec::new());
                }
                let array = current.as_array_mut().unwrap_or_else(|| unreachable!());
                while array.len() <= *array_index {
                    array.push(Value::Null);
                }
                if is_last {
                    array[*array_index] = value;
                    return;
                }
                let next_is_array = matches!(path.get(index + 1), Some(JsonPathSegment::Index(_)));
                if array[*array_index].is_null() {
                    array[*array_index] = if next_is_array {
                        Value::Array(Vec::new())
                    } else {
                        Value::Object(Map::new())
                    };
                }
                current = &mut array[*array_index];
            }
        }
    }
}

#[cfg(feature = "text-template")]
fn preview_output_spans(data: &PrintPreviewData) -> Vec<PrintPreviewOutputSpan> {
    if data.template_kind.as_deref() != Some(PrintTemplateKind::Text.label()) {
        return Vec::new();
    }

    let Some(template_path) = data.template_path.as_deref() else {
        return Vec::new();
    };
    let Ok(template_text) = std::fs::read_to_string(template_path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Value>(&data.data_json) else {
        return Vec::new();
    };

    crate::text_template::render_with_spans(&template_text, &json)
        .1
        .into_iter()
        .map(|span| PrintPreviewOutputSpan {
            path: span.path,
            start: span.start,
            end: span.end,
        })
        .collect()
}

#[cfg(not(feature = "text-template"))]
fn preview_output_spans(_data: &PrintPreviewData) -> Vec<PrintPreviewOutputSpan> {
    Vec::new()
}
