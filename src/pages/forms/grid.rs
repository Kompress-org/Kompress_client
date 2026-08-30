#[cfg(test)]
use super::state::FieldDefinition;
use super::state::FormState;
use crate::config::colors::themes::Theme;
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
use tui_pages::canvas::{
    AppMode, CanvasAction, CanvasTextInputHost, TextInputProvider, TextInputState,
};
use unicode_width::UnicodeWidthStr;

const GRID_ROW_LIMIT: i32 = 500;
const DIRTY_COLUMN_WIDTH: u16 = 2;
const ID_COLUMN_WIDTH: u16 = 10;
const MIN_DATA_COLUMN_WIDTH: u16 = 8;
const MAX_DATA_COLUMN_WIDTH: u16 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormGridColumn {
    pub field_index: usize,
    pub data_key: String,
    pub display_name: String,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormGridRow {
    pub id: i64,
    pub values: Vec<String>,
    pub baseline_values: Vec<String>,
}

pub struct FormGridState {
    pub columns: Vec<FormGridColumn>,
    pub rows: Vec<FormGridRow>,
    pub total_count: u64,
    pub selected_row: usize,
    pub selected_column: usize,
    pub column_offset: usize,
    pub editing: bool,
    pub cell_input: TextInputState<TextInputProvider>,
}

impl FormGridState {
    pub fn from_response(form: &FormState, response: Search2Response) -> Self {
        let columns = form
            .fields
            .iter()
            .enumerate()
            .map(|(index, field)| FormGridColumn {
                field_index: index,
                data_key: field.data_key.clone(),
                display_name: field.original_display_name.clone(),
                editable: !field.is_computed
                    && !form.server_owned_fields.contains(&index)
                    && !form.child_references.contains_key(&index)
                    && !form.is_reference_display(index)
                    && !form.is_filter_locked_field(index),
            })
            .collect::<Vec<_>>();
        let rows = response
            .hits
            .iter()
            .map(|hit| row_from_json(hit.id, &hit.content_json, &columns))
            .collect();

        let mut grid = Self {
            columns,
            rows,
            total_count: u64::try_from(response.total_count).unwrap_or_default(),
            selected_row: 0,
            selected_column: 0,
            column_offset: 0,
            editing: false,
            cell_input: TextInputState::from_text(""),
        };
        grid.refresh_cell_input();
        grid
    }

    pub fn select_cell(&mut self, record_id: i64, field_index: usize) {
        if record_id > 0
            && let Some(row) = self.rows.iter().position(|row| row.id == record_id)
        {
            self.selected_row = row;
        }
        self.selected_column = self
            .columns
            .iter()
            .position(|column| column.field_index == field_index)
            .unwrap_or_default();
        self.refresh_cell_input();
    }

    pub fn selected_field_index(&self) -> Option<usize> {
        self.columns
            .get(self.selected_column)
            .map(|column| column.field_index)
    }

    pub fn move_up(&mut self) {
        if self.selected_row_is_dirty() {
            return;
        }
        self.selected_row = self.selected_row.saturating_sub(1);
        self.refresh_cell_input();
    }

    pub fn move_down(&mut self) {
        if self.selected_row_is_dirty() {
            return;
        }
        if self.selected_row + 1 < self.rows.len() {
            self.selected_row += 1;
        }
        self.refresh_cell_input();
    }

    pub fn move_left(&mut self) {
        self.selected_column = self.selected_column.saturating_sub(1);
        if self.selected_column < self.column_offset {
            self.column_offset = self.selected_column;
        }
        self.refresh_cell_input();
    }

    pub fn move_right(&mut self) {
        if self.selected_column + 1 < self.columns.len() {
            self.selected_column += 1;
        }
        self.refresh_cell_input();
    }

    pub fn begin_edit(&mut self, append: bool) -> bool {
        if self.rows.is_empty() || !self.selected_column_is_editable() {
            return false;
        }
        self.editing = true;
        let value = self.current_value().cloned().unwrap_or_default();
        let cursor = if append { value.chars().count() } else { 0 };
        self.cell_input.set_text(value);
        self.cell_input.set_cursor_position(cursor);
        self.cell_input.enter_edit_mode();
        true
    }

    pub fn end_edit(&mut self) {
        self.sync_cell_input();
        self.editing = false;
        let _ = self.cell_input.exit_edit_mode();
        self.refresh_cell_input();
    }

    pub fn sync_cell_input(&mut self) {
        if !self.editing {
            return;
        }
        let value = self.cell_input.text();
        if let Some(current) = self.current_value_mut() {
            *current = value;
        }
    }

    fn refresh_cell_input(&mut self) {
        if self.editing {
            return;
        }
        let value = self.current_value().cloned().unwrap_or_default();
        self.cell_input.set_text(value);
        let _ = self.cell_input.exit_edit_mode();
    }

    pub fn dispatch_edit_action(&mut self, action: CanvasAction) {
        let leave_widget =
            matches!(action, CanvasAction::ExitEditMode) && self.cell_input.mode() != AppMode::Ins;
        let _ = CanvasTextInputHost::dispatch_canvas_action(&mut self.cell_input, action);
        self.sync_cell_input();
        if leave_widget {
            self.end_edit();
        }
    }

    pub fn handle_canvas_action(&mut self, action: &CanvasAction) {
        if self.editing {
            self.dispatch_edit_action(action.clone());
            return;
        }

        match action {
            CanvasAction::MoveUp | CanvasAction::PrevField => self.move_up(),
            CanvasAction::MoveDown | CanvasAction::NextField => self.move_down(),
            CanvasAction::MoveLeft => self.move_left(),
            CanvasAction::MoveRight => self.move_right(),
            CanvasAction::EnterEditMode => {
                self.begin_edit(false);
            }
            CanvasAction::EnterEditModeAfter => {
                self.begin_edit(true);
            }
            _ => {}
        }
    }

    fn displayed_value(&self, row: usize, column: usize) -> String {
        if self.editing && row == self.selected_row && column == self.selected_column {
            self.cell_input.text()
        } else {
            self.rows
                .get(row)
                .and_then(|row| row.values.get(column))
                .cloned()
                .unwrap_or_default()
        }
    }

    pub fn dirty_row_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.values != row.baseline_values)
            .count()
    }

    pub fn selected_column_is_editable(&self) -> bool {
        self.columns
            .get(self.selected_column)
            .is_some_and(|column| column.editable)
    }

    fn selected_row_is_dirty(&self) -> bool {
        self.rows
            .get(self.selected_row)
            .is_some_and(|row| row.values != row.baseline_values)
    }

    pub fn selected_row_edits(&self) -> Option<(i64, Vec<(usize, String)>)> {
        let row = self.rows.get(self.selected_row)?;
        let edits = row
            .values
            .iter()
            .zip(&row.baseline_values)
            .enumerate()
            .filter(|(_, (value, baseline))| value != baseline)
            .filter_map(|(column_index, (value, _))| {
                self.columns
                    .get(column_index)
                    .map(|column| (column.field_index, value.clone()))
            })
            .collect();
        Some((row.id, edits))
    }

    fn current_value(&self) -> Option<&String> {
        self.rows
            .get(self.selected_row)?
            .values
            .get(self.selected_column)
    }

    fn current_value_mut(&mut self) -> Option<&mut String> {
        self.rows
            .get_mut(self.selected_row)?
            .values
            .get_mut(self.selected_column)
    }
}

pub fn load_form_grid(
    grpc: &mut GrpcClient,
    form: &FormState,
    selected_field: usize,
) -> Result<FormGridState> {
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
    .context("Failed to load the table grid")?;
    let mut grid = FormGridState::from_response(form, response);
    grid.select_cell(form.id, selected_field);
    Ok(grid)
}

fn row_from_json(id: i64, content_json: &str, columns: &[FormGridColumn]) -> FormGridRow {
    let content = serde_json::from_str::<HashMap<String, Value>>(content_json).unwrap_or_default();
    let values: Vec<String> = columns
        .iter()
        .map(|column| {
            content
                .get(&column.data_key)
                .map(json_value_to_string)
                .unwrap_or_default()
        })
        .collect();
    FormGridRow {
        id,
        baseline_values: values.clone(),
        values,
    }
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
    let width = column
        .display_name
        .width()
        .max(content_width)
        .saturating_add(2);
    u16::try_from(width)
        .unwrap_or(MAX_DATA_COLUMN_WIDTH)
        .clamp(MIN_DATA_COLUMN_WIDTH, MAX_DATA_COLUMN_WIDTH)
}

fn visible_columns(grid: &FormGridState, width: u16) -> Vec<(usize, u16)> {
    let mut start = grid.column_offset.min(grid.selected_column);
    let mut visible = visible_columns_from(grid, width, start);
    if !visible
        .iter()
        .any(|(index, _)| *index == grid.selected_column)
    {
        start = grid.selected_column;
        visible = visible_columns_from(grid, width, start);
    }
    visible
}

fn visible_columns_from(grid: &FormGridState, width: u16, start: usize) -> Vec<(usize, u16)> {
    let mut remaining = width.saturating_sub(DIRTY_COLUMN_WIDTH + ID_COLUMN_WIDTH + 2);
    let mut visible = Vec::new();
    for index in start..grid.columns.len() {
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

fn value_with_cursor(value: &str, cursor: usize) -> String {
    let byte = value
        .char_indices()
        .nth(cursor)
        .map_or(value.len(), |(index, _)| index);
    format!("{}│{}", &value[..byte], &value[byte..])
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
    _focused: bool,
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
    let dirty = grid.dirty_row_count();
    let header = Line::from(vec![
        Span::styled(
            table_name.to_string(),
            theme.text.add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "  {} rows  ·  showing {}  ·  {} dirty",
                grid.total_count, loaded, dirty
            ),
            theme.muted,
        ),
    ]);
    f.render_widget(Paragraph::new(header), chunks[0]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border);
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
                let row_index = start + offset;
                let dirty = row.values != row.baseline_values;
                let mut cells = vec![
                    Cell::from(if dirty { "●" } else { "" }),
                    Cell::from(row.id.to_string()),
                ];
                cells.extend(visible.iter().map(|(index, _)| {
                    let value = grid.displayed_value(row_index, *index);
                    let value = if grid.editing
                        && row_index == grid.selected_row
                        && *index == grid.selected_column
                    {
                        value_with_cursor(&value, grid.cell_input.cursor_position())
                    } else {
                        value
                    };
                    let mut cell = Cell::from(value);
                    if row_index == grid.selected_row && *index == grid.selected_column {
                        cell = cell.style(theme.active_item);
                    }
                    cell
                }));
                let rendered = Row::new(cells);
                if row_index == grid.selected_row {
                    rendered.style(theme.selection)
                } else {
                    rendered.style(theme.text)
                }
            })
            .collect::<Vec<_>>();
        let mut headers = vec![Cell::from(""), Cell::from("ID")];
        headers.extend(
            visible
                .iter()
                .map(|(index, _)| Cell::from(grid.columns[*index].display_name.clone())),
        );
        let mut widths = vec![
            Constraint::Length(DIRTY_COLUMN_WIDTH),
            Constraint::Length(ID_COLUMN_WIDTH),
        ];
        widths.extend(visible.iter().map(|(_, width)| Constraint::Length(*width)));
        let table = Table::new(rows, widths)
            .header(Row::new(headers).style(theme.statusline_mode))
            .column_spacing(1);
        f.render_widget(table, inner);
    }

    let column_status = if grid.columns.is_empty() {
        "no data columns".to_string()
    } else {
        let visible = visible_columns(grid, area.width);
        format!(
            "columns {}-{} of {}",
            visible.first().map_or(1, |(index, _)| index + 1),
            visible.last().map_or(1, |(index, _)| index + 1),
            grid.columns.len()
        )
    };
    let controls = if grid.editing && grid.cell_input.mode() == AppMode::Ins {
        "editing cell  ·  Esc normal mode"
    } else if grid.editing {
        "cell normal mode  ·  i insert  ·  Esc finish editing"
    } else if grid.dirty_row_count() > 0 {
        "row locked while dirty  ·  i edit  ·  Space+G move to form"
    } else if !grid.selected_column_is_editable() {
        "read-only cell  ·  arrows move  ·  Space+G form"
    } else {
        "↑/↓ rows  ·  ←/→ cells  ·  i edit  ·  Space+G form"
    };
    f.render_widget(
        Paragraph::new(format!("{}  ·  {}", controls, column_status)).style(theme.muted),
        chunks[2],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::search2::search2_response::Hit;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use tui_pages::{
        ActionContext, ActionOutcome, FocusTarget, PageFocusBuilder, PageSpec, RuntimeContext,
        TuiActionHandler, TuiPages,
    };

    impl tui_pages::canvas::CanvasWidgetState for FormGridState {
        fn canvas_textinput_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextInputHost> {
            (focus_index == 0).then_some(&self.cell_input as &dyn CanvasTextInputHost)
        }

        fn canvas_textinput(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextInputHost> {
            (focus_index == 0).then_some(&mut self.cell_input as &mut dyn CanvasTextInputHost)
        }

        fn canvas_textinput_entered_ref(&self, focus_index: usize) -> Option<&bool> {
            (focus_index == 0).then_some(&self.editing)
        }

        fn canvas_textinput_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
            (focus_index == 0).then_some(&mut self.editing)
        }
    }

    struct GridHandler;

    impl TuiActionHandler<(), (), FormGridState> for GridHandler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: (),
            _ctx: ActionContext<()>,
            _state: &mut FormGridState,
            _runtime: RuntimeContext<'_, ()>,
        ) -> Result<ActionOutcome<()>, Self::Error> {
            Ok(ActionOutcome::none())
        }
    }

    fn grid_page(_view: &(), _grid: &FormGridState, _focus: Option<&FocusTarget>) -> PageSpec {
        PageSpec::new().focus(PageFocusBuilder::new().canvas_field(0))
    }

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

    fn form(fields: Vec<FieldDefinition>) -> FormState {
        FormState::new("sales".to_string(), "invoices".to_string(), fields)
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
        let form = form(vec![
            field("number", "Invoice no."),
            field("customer", "Customer"),
        ]);
        let grid = FormGridState::from_response(&form, response);

        assert_eq!(grid.rows[0].id, 42);
        assert_eq!(grid.rows[0].values, ["INV-42", "Acme"]);
    }

    #[test]
    fn movement_stays_inside_loaded_snapshot() {
        let mut grid = FormGridState {
            columns: vec![FormGridColumn {
                field_index: 0,
                data_key: "number".to_string(),
                display_name: "Number".to_string(),
                editable: true,
            }],
            rows: vec![
                FormGridRow {
                    id: 1,
                    values: vec!["one".to_string()],
                    baseline_values: vec!["one".to_string()],
                },
                FormGridRow {
                    id: 2,
                    values: vec!["two".to_string()],
                    baseline_values: vec!["two".to_string()],
                },
            ],
            total_count: 2,
            selected_row: 0,
            selected_column: 0,
            column_offset: 0,
            editing: false,
            cell_input: TextInputState::from_text(""),
        };

        grid.move_up();
        grid.move_left();
        assert_eq!((grid.selected_row, grid.column_offset), (0, 0));
        grid.move_down();
        grid.move_down();
        grid.move_right();
        assert_eq!((grid.selected_row, grid.column_offset), (1, 0));
    }

    #[test]
    fn selected_column_preserves_its_source_form_field() {
        let mut grid = FormGridState {
            columns: vec![
                FormGridColumn {
                    field_index: 2,
                    data_key: "number".to_string(),
                    display_name: "Number".to_string(),
                    editable: true,
                },
                FormGridColumn {
                    field_index: 5,
                    data_key: "customer".to_string(),
                    display_name: "Customer".to_string(),
                    editable: true,
                },
            ],
            rows: vec![FormGridRow {
                id: 42,
                values: vec!["INV-42".to_string(), "Acme".to_string()],
                baseline_values: vec!["INV-42".to_string(), "Old".to_string()],
            }],
            total_count: 1,
            selected_row: 0,
            selected_column: 0,
            column_offset: 0,
            editing: false,
            cell_input: TextInputState::from_text(""),
        };

        grid.select_cell(42, 5);

        assert_eq!(grid.selected_column, 1);
        assert_eq!(grid.selected_field_index(), Some(5));
        assert_eq!(
            grid.selected_row_edits(),
            Some((42, vec![(5, "Acme".to_string())]))
        );
    }

    #[test]
    fn editing_tracks_only_changed_cells_on_the_selected_row() {
        let response = Search2Response {
            hits: vec![
                Hit {
                    id: 42,
                    content_json: r#"{"number":"INV-42"}"#.to_string(),
                    ..Default::default()
                },
                Hit {
                    id: 43,
                    content_json: r#"{"number":"INV-43"}"#.to_string(),
                    ..Default::default()
                },
            ],
            total_count: 2,
        };
        let form = form(vec![field("number", "Invoice no.")]);
        let mut grid = FormGridState::from_response(&form, response);

        assert!(grid.begin_edit(true));
        grid.cell_input.insert_char('A').unwrap();
        grid.end_edit();
        grid.move_down();

        assert_eq!(grid.dirty_row_count(), 1);
        assert_eq!(grid.selected_row, 0);
        assert_eq!(
            grid.selected_row_edits(),
            Some((42, vec![(0, "INV-42A".to_string())]))
        );
    }

    #[test]
    fn cell_editing_uses_character_positions_for_unicode() {
        let response = Search2Response {
            hits: vec![Hit {
                id: 7,
                content_json: r#"{"customer":"Žaba"}"#.to_string(),
                ..Default::default()
            }],
            total_count: 1,
        };
        let form = form(vec![field("customer", "Customer")]);
        let mut grid = FormGridState::from_response(&form, response);

        assert!(grid.begin_edit(false));
        grid.cell_input.move_right().unwrap();
        grid.cell_input.delete_forward().unwrap();
        grid.cell_input.insert_char('i').unwrap();
        grid.sync_cell_input();

        assert_eq!(grid.rows[0].values[0], "Žiba");
    }

    #[test]
    fn tui_pages_textinput_hook_owns_grid_typing_paste_and_exit() {
        let response = Search2Response {
            hits: vec![Hit {
                id: 7,
                content_json: r#"{"customer":"Seed"}"#.to_string(),
                ..Default::default()
            }],
            total_count: 1,
        };
        let mut grid =
            FormGridState::from_response(&form(vec![field("customer", "Customer")]), response);
        let mut tui = TuiPages::<(), ()>::builder(())
            .page_fn(grid_page)
            .handler(GridHandler)
            .canvas_textinput_widget(0)
            .build();
        tui.refresh_page(&grid);

        tui.handle_key(
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            &mut grid,
        )
        .unwrap();
        tui.handle_key(
            KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
            &mut grid,
        )
        .unwrap();
        tui.handle_key(
            KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
            &mut grid,
        )
        .unwrap();
        tui.handle_paste("hoj", &mut grid).unwrap();
        grid.sync_cell_input();
        assert_eq!(grid.rows[0].values[0], "SeedAhoj");

        tui.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &mut grid)
            .unwrap();
        assert!(grid.editing);
        assert_eq!(grid.cell_input.mode(), AppMode::Nor);
        tui.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &mut grid)
            .unwrap();
        assert!(!grid.editing);
    }
}
