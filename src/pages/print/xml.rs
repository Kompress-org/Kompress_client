use super::state::PrintState;
use crate::config::storage::ClientPaths;
use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use std::path::PathBuf;

pub(super) fn write_xml_output(
    page: &PrintState,
    export_value: &serde_json::Value,
    client_paths: &ClientPaths,
    output_dir: &std::path::Path,
) -> Result<PathBuf, String> {
    let template = page
        .selected_template()
        .ok_or_else(|| "Select a print template before exporting XML.".to_string())?;
    let root_name = template
        .template_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(xml_element_name)
        .unwrap_or_else(|| "document".to_string());
    let output_filename = crate::config::storage::sanitise_generated_filename(&format!(
        "{}.export.xml",
        template
            .template_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("document")
    ));
    let output_path = client_paths
        .resolve_output_path(output_dir, None, &output_filename)
        .map_err(|error| error.to_string())?;
    let xml = value_to_xml(&root_name, export_value)?;
    std::fs::write(&output_path, xml).map_err(|error| {
        format!(
            "Failed to write XML output {}: {error}",
            output_path.display()
        )
    })?;
    Ok(output_path)
}

fn value_to_xml(root_name: &str, value: &serde_json::Value) -> Result<Vec<u8>, String> {
    let root_name = xml_element_name(root_name);
    let mut writer = Writer::new_with_indent(Vec::new(), ' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(|error| format!("Failed to encode XML declaration: {error}"))?;
    write_xml_element(&mut writer, &root_name, value)?;
    Ok(writer.into_inner())
}

fn write_xml_element(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    value: &serde_json::Value,
) -> Result<(), String> {
    let name = xml_element_name(name);
    match value {
        serde_json::Value::Null => writer
            .write_event(Event::Empty(BytesStart::new(&name)))
            .map_err(|error| format!("Failed to encode XML element '{name}': {error}")),
        serde_json::Value::Object(fields) => {
            writer
                .write_event(Event::Start(BytesStart::new(&name)))
                .map_err(|error| format!("Failed to encode XML element '{name}': {error}"))?;
            for (field_name, field_value) in fields {
                write_xml_element(writer, field_name, field_value)?;
            }
            writer
                .write_event(Event::End(BytesEnd::new(&name)))
                .map_err(|error| format!("Failed to encode XML element '{name}': {error}"))
        }
        serde_json::Value::Array(items) => {
            writer
                .write_event(Event::Start(BytesStart::new(&name)))
                .map_err(|error| format!("Failed to encode XML element '{name}': {error}"))?;
            for item in items {
                write_xml_element(writer, "item", item)?;
            }
            writer
                .write_event(Event::End(BytesEnd::new(&name)))
                .map_err(|error| format!("Failed to encode XML element '{name}': {error}"))
        }
        scalar => {
            writer
                .write_event(Event::Start(BytesStart::new(&name)))
                .map_err(|error| format!("Failed to encode XML element '{name}': {error}"))?;
            let text = match scalar {
                serde_json::Value::Bool(value) => value.to_string(),
                serde_json::Value::Number(value) => value.to_string(),
                serde_json::Value::String(value) => value.clone(),
                _ => unreachable!("objects, arrays, and null are handled above"),
            };
            writer
                .write_event(Event::Text(BytesText::new(&text)))
                .map_err(|error| format!("Failed to encode XML element '{name}': {error}"))?;
            writer
                .write_event(Event::End(BytesEnd::new(&name)))
                .map_err(|error| format!("Failed to encode XML element '{name}': {error}"))
        }
    }
}

fn xml_element_name(name: &str) -> String {
    let mut normalized = String::with_capacity(name.len().max(1));
    for (index, character) in name.chars().enumerate() {
        let valid = if index == 0 {
            character == '_' || character.is_alphabetic()
        } else {
            character == '_' || character == '-' || character == '.' || character.is_alphanumeric()
        };
        normalized.push(if valid { character } else { '_' });
    }
    if normalized.is_empty() {
        "document".to_string()
    } else {
        normalized
    }
}

#[cfg(test)]
mod tests {
    use super::{value_to_xml, write_xml_output, xml_element_name};
    use crate::config::storage::ClientPaths;
    use crate::pages::print::state::{PrintState, PrintTemplate, PrintTemplateKind};
    use serde_json::json;

    #[test]
    fn xml_uses_the_same_nested_values_and_escapes_text() {
        let value = json!({
            "number": "2026-001",
            "paid": false,
            "customer": { "name": "A & B <Company>" },
            "lines": [
                { "description": "Consulting", "quantity": 2 },
                { "description": "Hosting", "quantity": 1 }
            ],
            "note": null
        });

        let xml = String::from_utf8(value_to_xml("invoice", &value).unwrap()).unwrap();

        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(xml.contains("<invoice>"));
        assert!(xml.contains("<name>A &amp; B &lt;Company&gt;</name>"));
        assert!(xml.contains("<paid>false</paid>"));
        assert_eq!(xml.matches("<item>").count(), 2);
        assert!(xml.contains("<quantity>2</quantity>"));
        assert!(xml.contains("<note/>"));
        assert!(xml.ends_with("</invoice>"));
    }

    #[test]
    fn xml_is_indented_and_keeps_the_line_breaks_of_a_text() {
        let value = json!({ "lines": [{ "quantity": 2 }], "note": "one\r\ntwo ]]>" });
        let xml = String::from_utf8(value_to_xml("invoice", &value).unwrap()).unwrap();
        // A plain \r would be read back as \n.
        assert_eq!(
            xml,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<invoice>
  <lines>
    <item>
      <quantity>2</quantity>
    </item>
  </lines>
  <note>one&#13;
two ]]&gt;</note>
</invoice>"#
        );
    }

    #[test]
    fn xml_element_names_are_always_valid() {
        assert_eq!(xml_element_name("invoice number"), "invoice_number");
        assert_eq!(xml_element_name("9items"), "_items");
        assert_eq!(xml_element_name(""), "document");
    }

    #[test]
    fn xml_output_is_created_in_the_configured_output_directory() {
        let root = std::env::temp_dir().join(format!(
            "kompress_print_xml_{}_{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let output_dir = root.join("missing").join("exports");
        let paths =
            ClientPaths::from_roots(root.join("config"), root.join("data"), root.join("state"));
        let mut page = PrintState::new(None);
        page.templates = vec![PrintTemplate {
            name: "invoice".to_string(),
            template_path: root.join("templates").join("invoice.typ"),
            kind: PrintTemplateKind::Typst,
            field_paths: Vec::new(),
            template_revision_id: Some(1),
        }];
        page.selected_template_index = Some(0);

        let output = write_xml_output(&page, &json!({"id": 1}), &paths, &output_dir).unwrap();

        assert_eq!(output, output_dir.join("invoice.export.xml"));
        assert!(output.is_file());
        std::fs::remove_dir_all(root).unwrap();
    }
}
