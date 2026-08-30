use crate::config::colors::themes::Theme;
use super::state::{FieldDefinition, FormState};
use crate::services::grpc_client::GrpcClient;
use anyhow::{Context, Result};
use common::proto::komp_ac::search2::{Search2Request, Search2Response};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table},
};
use serde_json::Value;
use std::collections::HashMap;
use unicode_width::UnicodeWidthStr;

const GRID_ROW_LIMIT: i32 = 500;
const ID_COLUMN_WIDTH: u16 = 10;
const MIN_DATA_COLUMN_WIDTH: u16 = 8;
const MAX_DATA_COLUMN_WIDTH: u16 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormGridColumn {
    pub data_key: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormGridRow {
    pub id: i64,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormGridState {
    pub columns: Vec<FormGridColumn>,
    pub rows: Vec<FormGridRow>,
    pub total_count: u64,
    pub selected_row: usize,
    pub column_offset: usize,
}

impl FormGridState {
    pub fn from_response(fields: &[FieldDefinition], response: Search2Response) -> Self {
        let columns = fields
            .iter()
            .map(|field| FormGridColumn {
                data_key: field.data_key.clone(),
                display_name: field.original_display_name.clone(),
            })
            .collect::<Vec<_>>();
        let rows = response
            .hits
            .iter()
            .map(|hit| row_from_json(hit.id, &hit.content_json, &columns))
            .collect();

        Self {
            columns,
            rows,
            total_count: u64::try_from(response.total_count).unwrap_or_default(),
            selected_row: 0,
            column_offset: 0,
        }
    }

    pub fn move_up(&mut self) {
        self.selected_row = self.selected_row.saturating_sub(1);
    }

    pub fn move_down(&mut self) {
        if self.selected_row + 1 < self.rows.len() {
            self.selected_row += 1;
        }
    }

    pub fn move_left(&mut self) {
        self.column_offset = self.column_offset.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        if self.column_offset + 1 < self.columns.len() {
            self.column_offset += 1;
        }
    }
}

pub fn load_form_grid(grpc: &mut GrpcClient, form: &FormState) -> Result<FormGridState> {
    let request = Search2Request {
        profile_name: form.profile_name.clone(),
        table_name: form.table_name.clone(),
        column_filters: Vec::new(),
        text_query: None,
        limit: Some(GRID_ROW_LIMIT),
        order_by: Some("id".to_string()),
        order_desc: Some(true),
    };
    let response = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(grpc.search_table(request))
    })
    .context("Failed to load the read-only table grid")?;
    Ok(FormGridState::from_response(&form.fields, response))
}

fn row_from_json(id: i64, content_json: &str, columns: &[FormGridColumn]) -> FormGridRow {
    let content = serde_json::from_str::<HashMap<String, Value>>(content_json).unwrap_or_default();
    let values = columns
        .iter()
        .map(|column| {
            content
                .get(&column.data_key)
                .map(json_value_to_string)
                .unwrap_or_default()
        })
        .collect();
    FormGridRow { id, values }
}

fn json_value_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => value.clone(),
        Value::Array(values) => values
            .iter()
            .map(json_value_to_string)
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(_) => value.to_string(),
    }
}

fn column_width(column: &FormGridColumn, rows: &[FormGridRow], index: usize) -> u16 {
    let content_width = rows
        .iter()
        .map(|row| row.values.get(index).map_or(0, |value| value.width()))
        .max()
        .unwrap_or_default();
    let width = column.display_name.width().max(content_width).saturating_add(2);
    u16::try_from(width)
        .unwrap_or(MAX_DATA_COLUMN_WIDTH)
        .clamp(MIN_DATA_COLUMN_WIDTH, MAX_DATA_COLUMN_WIDTH)
}

fn visible_columns(grid: &FormGridState, width: u16) -> Vec<(usize, u16)> {
    let mut remaining = width.saturating_sub(ID_COLUMN_WIDTH + 1);
    let mut visible = Vec::new();
    for index in grid.column_offset..grid.columns.len() {
        let column_width = column_width(&grid.columns[index], &grid.rows, index);
        if !visible.is_empty() && column_width > remaining {
            break;
        }
        let allocated = column_width.min(remaining.max(MIN_DATA_COLUMN_WIDTH));
        visible.push((index, allocated));
        remaining = remaining.saturating_sub(allocated);
        if remaining < MIN_DATA_COLUMN_WIDTH {
            break;
        }
    }
    visible
}

fn visible_row_start(selected: usize, row_count: usize, capacity: usize) -> usize {
    if capacity == 0 || row_count <= capacity {
        return 0;
    }
    selected
        .saturating_sub(capacity / 2)
        .min(row_count.saturating_sub(capacity))
}

pub fn render_form_grid(
    f: &mut Frame,
    area: Rect,
    grid: &FormGridState,
    table_name: &str,
    theme: &Theme,
    focused: bool,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .split(area);
    let loaded = grid.rows.len();
    let header = Line::from(vec![
        Span::styled(table_name.to_string(), theme.text.add_modifier(Modifier::BOLD)),
        Span::styled(
            format!("  {} rows  ·  showing {}  ·  read-only", grid.total_count, loaded),
            theme.muted,
        ),
    ]);
    f.render_widget(Paragraph::new(header), chunks[0]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(if focused { theme.border_active } else { theme.border });
    let inner = block.inner(chunks[1]);
    f.render_widget(block, chunks[1]);

    if grid.rows.is_empty() {
        f.render_widget(
            Paragraph::new("No rows to display")
                .style(theme.muted)
                .alignment(Alignment::Center),
            inner,
        );
    } else {
        let visible = visible_columns(grid, inner.width);
        let capacity = usize::from(inner.height.saturating_sub(1));
        let start = visible_row_start(grid.selected_row, grid.rows.len(), capacity);
        let end = start.saturating_add(capacity).min(grid.rows.len());
        let rows = grid.rows[start..end]
            .iter()
            .enumerate()
            .map(|(offset, row)| {
                let mut cells = vec![Cell::from(row.id.to_string())];
                cells.extend(visible.iter().map(|(index, _)| {
                    Cell::from(row.values.get(*index).cloned().unwrap_or_default())
                }));
                let rendered = Row::new(cells);
                if start + offset == grid.selected_row {
                    rendered.style(theme.selection)
                } else {
                    rendered.style(theme.text)
                }
            })
            .collect::<Vec<_>>();
        let mut headers = vec![Cell::from("ID")];
        headers.extend(
            visible
                .iter()
                .map(|(index, _)| Cell::from(grid.columns[*index].display_name.clone())),
        );
        let mut widths = vec![Constraint::Length(ID_COLUMN_WIDTH)];
        widths.extend(visible.iter().map(|(_, width)| Constraint::Length(*width)));
        let table = Table::new(rows, widths)
            .header(Row::new(headers).style(theme.statusline_mode))
            .column_spacing(1);
        f.render_widget(table, inner);
    }

    let column_status = if grid.columns.is_empty() {
        "no data columns".to_string()
    } else {
        format!(
            "columns {}-{} of {}",
            grid.column_offset + 1,
            visible_columns(grid, area.width).len() + grid.column_offset,
            grid.columns.len()
        )
    };
    f.render_widget(
        Paragraph::new(format!(
            "↑/↓ rows  ·  ←/→ columns  ·  Space+G form  ·  {}",
            column_status
        ))
        .style(theme.muted),
        chunks[2],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::search2::search2_response::Hit;

    fn field(key: &str, label: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: label.to_string(),
            display_name: label.to_string(),
            data_key: key.to_string(),
            data_type: "text".to_string(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    #[test]
    fn response_rows_follow_form_column_order() {
        let response = Search2Response {
            hits: vec![Hit {
                id: 42,
                content_json: r#"{"customer":"Acme","number":"INV-42"}"#.to_string(),
                ..Default::default()
            }],
            total_count: 1,
        };
        let grid = FormGridState::from_response(
            &[field("number", "Invoice no."), field("customer", "Customer")],
            response,
        );

        assert_eq!(grid.rows[0].id, 42);
        assert_eq!(grid.rows[0].values, ["INV-42", "Acme"]);
    }

    #[test]
    fn movement_stays_inside_loaded_snapshot() {
        let mut grid = FormGridState {
            columns: vec![FormGridColumn {
                data_key: "number".to_string(),
                display_name: "Number".to_string(),
            }],
            rows: vec![
                FormGridRow { id: 1, values: vec!["one".to_string()] },
                FormGridRow { id: 2, values: vec!["two".to_string()] },
            ],
            total_count: 2,
            selected_row: 0,
            column_offset: 0,
        };

        grid.move_up();
        grid.move_left();
        assert_eq!((grid.selected_row, grid.column_offset), (0, 0));
        grid.move_down();
        grid.move_down();
        grid.move_right();
        assert_eq!((grid.selected_row, grid.column_offset), (1, 0));
    }
}
