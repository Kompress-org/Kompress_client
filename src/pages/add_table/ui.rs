use crate::components::render_button;
use crate::components::{Pane, PaneGroup, PaneLayoutContext, PaneSpec};
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_table::data::{AddTableState, AddTableStep};
use crate::pages::add_table::state::{AddTableButton, AddTablePageState, AddTableSection};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render_add_table(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddTablePageState,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

    let main_block = Block::default()
        .title(format!(" {} ", crate::tr!("add-table-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
        .style(theme.app_bg);
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(inner_area);

    render_header(f, main_chunks[0], theme, state);

    let wide = main_chunks[1].width >= 110;
    pane_layout.activate(
        "main",
        if wide {
            "wide.editor"
        } else {
            "compact.editor"
        },
    );
    let middle_chunks = if wide {
        PaneGroup::horizontal([
            PaneSpec::new("wide.editor", 42).min_size(36),
            PaneSpec::new("wide.preview", 58).min_size(36),
        ])
        .split(main_chunks[1], pane_layout, "main")
    } else {
        PaneGroup::vertical([
            PaneSpec::new("compact.editor", 18).min_size(10),
            PaneSpec::new("compact.preview", 14).min_size(10),
        ])
        .split(main_chunks[1], pane_layout, "main")
    };

    let suggestions_anchor = if state.state().step == AddTableStep::Columns {
        let step_anchor = render_columns_step(f, middle_chunks[0], theme, state, focus_query);
        let preview_anchor =
            render_definition_preview(f, middle_chunks[1], theme, state, focus_query);
        step_anchor.or(preview_anchor)
    } else {
        let step_anchor =
            render_options_step(f, middle_chunks[0], theme, state, pane_layout, focus_query);
        let preview_anchor =
            render_definition_preview(f, middle_chunks[1], theme, state, focus_query);
        step_anchor.or(preview_anchor)
    };

    render_buttons(f, main_chunks[2], theme, state, focus_query);

    suggestions_anchor
}

fn render_header(f: &mut Frame, area: Rect, theme: &Theme, state: &AddTablePageState) {
    let editor_data = state.editor.data_provider();
    let profile_display = if editor_data.creating_new_profile {
        let profile_name = editor_data.profile_name_input.trim();
        if profile_name.is_empty() {
            "<new profile>"
        } else {
            profile_name
        }
    } else {
        editor_data.profile_name.as_str()
    };
    let table_display = if editor_data.table_name.trim().is_empty() {
        "<unnamed>"
    } else {
        editor_data.table_name.trim()
    };
    let indexed_count = editor_data
        .columns
        .iter()
        .filter(|column| column.indexed)
        .count();
    // A link is a column with a `link(...)` type, counted like any other.
    let relation_count = editor_data
        .columns
        .iter()
        .filter(|column| common::field_type::FieldType::parse(&column.data_type)
            .is_ok_and(|kind| kind.link_target().is_some()))
        .count();

    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", profile_display),
            theme.text,
        )),
        Line::from(Span::styled(
            format!("Table: {}", table_display),
            theme.text,
        )),
        Line::from(Span::styled(
            format!(
                "Step: {}  Columns: {}  Indexes: {}  Relations: {}",
                match state.state().step {
                    AddTableStep::Columns => "columns",
                    AddTableStep::Options => "indexes, auto-update and money",
                },
                editor_data.columns.len(),
                indexed_count,
                relation_count
            ),
            theme.text,
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(theme.app_bg),
    );
    f.render_widget(header, area);
}

fn render_columns_step(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddTablePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let input_height = state.editor.visible_field_count() as u16 + 1;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(input_height),
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Min(0),
        ])
        .split(area);

    let anchor = render_input_panel(f, chunks[0], theme, state, focus_query);
    if (state.state().rate_input() || common::field_type::FieldType::parse(&state.state().column_type_input).is_ok_and(|kind| kind.is_money()))
        && !state.state().conversion_available() && state.state().owner_rate_input.is_empty() {
        f.render_widget(Paragraph::new(crate::tr!("conversion-date-required")).style(theme.muted), chunks[1]);
    }
    render_button(
        f,
        chunks[2],
        " Add column ",
        focus_query.is_focused(&FocusTarget::Button((AddTableButton::AddColumn).into())),
        theme,
    );
    anchor
}

fn render_options_step(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddTablePageState,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let active = if section_has_focus(focus_query, AddTableSection::Relations.id()) {
        "options.relations"
    } else {
        "options.columns"
    };
    pane_layout.activate("options", active);
    let chunks = PaneGroup::vertical([
        PaneSpec::new("options.columns", 1).min_size(6),
        PaneSpec::new("options.relations", 1).min_size(6),
    ])
    .gap(1)
    .split(area, pane_layout, "options");

    render_user_columns(f, chunks[0], theme, state, focus_query, true);
    render_relations(f, chunks[1], theme, state, focus_query);
    None
}

fn render_input_panel(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddTablePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let active_field_rect = if focus_query.is_on_canvas() {
        render_canvas(f, area, &state.editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, area, &state.editor, &theme.styles)
    };
    if state.editor.mode() == tui_pages::canvas::AppMode::Ins {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}

fn render_user_columns(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddTablePageState,
    focus_query: &FocusQuery,
    indexing_enabled: bool,
) {
    let has_focus = section_has_focus(focus_query, AddTableSection::Columns.id());
    let block = Pane::new("User columns").focused(has_focus).block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut rows = state
        .state()
        .columns
        .iter()
        .map(|column| {
            Row::new(vec![
                Cell::from(if column.indexed {
                    "[x]"
                } else if indexing_enabled {
                    "[ ]"
                } else {
                    ""
                }),
                Cell::from(column.name.clone()),
                Cell::from(column.data_type.clone()),
                Cell::from(if column.quantity_ledger { "yes" } else { "no" }),
            ])
            .style(theme.text)
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        rows.push(
            Row::new(vec![
                Cell::from(""),
                Cell::from(crate::tr!("table-no-columns")),
                Cell::from(""),
                Cell::from(""),
            ])
            .style(theme.muted),
        );
    }

    let table = Table::new(
        rows,
        [
            Constraint::Length(7),
            Constraint::Percentage(35),
            Constraint::Percentage(25),
            Constraint::Percentage(20),
        ],
    )
    .header(table_header(
        [
            crate::tr!("table-header-index"),
            crate::tr!("table-header-name"),
            crate::tr!("table-header-type"),
            "Quantity ledger".to_string(),
        ],
        theme,
    ))
    .row_highlight_style(row_highlight_style(theme))
    .highlight_symbol("");
    f.render_stateful_widget(table, inner, &mut state.state_mut().column_table_state);
}

fn render_relations(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddTablePageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, AddTableSection::Relations.id());
    let block = Pane::new("Relations").focused(has_focus).block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut rows = state
        .state()
        .relation_tables
        .iter()
        .map(|table_name| {
            Row::new(vec![
                Cell::from(format!("link({table_name})")),
                Cell::from(table_name.clone()),
            ])
            .style(theme.text)
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        rows.push(
            Row::new(vec![
                Cell::from(""),
                Cell::from(crate::tr!("table-no-existing-tables")),
            ])
            .style(theme.muted),
        );
    }

    let table = Table::new(rows, [Constraint::Length(10), Constraint::Percentage(100)])
        .header(table_header(
            [
                crate::tr!("table-header-mode"),
                crate::tr!("table-header-table"),
            ],
            theme,
        ))
        .row_highlight_style(row_highlight_style(theme))
        .highlight_symbol("");
    f.render_stateful_widget(table, inner, &mut state.state_mut().link_table_state);
}

fn render_definition_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddTablePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let has_focus = (state.state().step == AddTableStep::Columns
        && section_has_focus(focus_query, AddTableSection::Columns.id()))
        || (state.state().step == AddTableStep::Options
            && section_has_focus(focus_query, AddTableSection::Preview.id()));
    let block = Pane::new("Table definition preview")
        .focused(has_focus)
        .block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = preview_rows(state.state(), state.state().step, theme);
    let table = Table::new(
        rows,
        [
            Constraint::Length(if state.state().step == AddTableStep::Options {
                9
            } else {
                5
            }),
            Constraint::Percentage(28),
            Constraint::Percentage(22),
            Constraint::Percentage(16),
            Constraint::Percentage(28),
        ],
    )
    .header(table_header(
        [
            if state.state().step == AddTableStep::Options {
                "Display".to_string()
            } else {
                crate::tr!("table-header-sel")
            },
            crate::tr!("table-header-column"),
            crate::tr!("table-header-type"),
            crate::tr!("table-header-option"),
            crate::tr!("table-header-created-by"),
        ],
        theme,
    ))
    .row_highlight_style(row_highlight_style(theme))
    .highlight_symbol("");

    if has_focus {
        f.render_stateful_widget(table, inner, &mut state.state_mut().preview_table_state);
    } else {
        f.render_widget(table, inner);
    }
    None
}

fn preview_rows<'a>(state: &AddTableState, step: AddTableStep, theme: &Theme) -> Vec<Row<'a>> {
    let mut rows = vec![
        preview_row(
            theme,
            if step == AddTableStep::Options && state.row_display_columns.is_empty() {
                "[x]"
            } else if step == AddTableStep::Options {
                "[ ]"
            } else {
                ""
            },
            "id",
            "BIGSERIAL",
            "primary key",
            "system",
        ),
        preview_row(theme, "", "deleted", "BOOLEAN", "default false", "system"),
    ];

    if state.columns.is_empty() {
        rows.push(
            Row::new(vec![
                Cell::from(""),
                Cell::from(crate::tr!("table-no-user-columns")),
                Cell::from(""),
                Cell::from(""),
                Cell::from(""),
            ])
            .style(theme.muted),
        );
    } else {
        for column in &state.columns {
            let option = match (
                column.indexed,
                common::field_type::FieldType::parse(&column.data_type)
                    .is_ok_and(|kind| kind.is_money()),
            ) {
                (true, true) => format!(
                    "indexed, {}, {}",
                    column.currency,
                    column.money_mode.label()
                ),
                (true, false) => "indexed".to_string(),
                (false, true) => format!("{}, {}", column.currency, column.money_mode.label()),
                (false, false) => String::new(),
            };
            let option = if let Some(rate) = &column.exchange_rate {
                let source = if rate.owner_rate_column.is_empty() {
                    rate.date_column.clone()
                } else {
                    format!("{}.{}", state.owner_link_input, rate.owner_rate_column)
                };
                format!("{} → {}, {}", rate.source_currency, rate.target_currency, source)
            } else if common::field_type::FieldType::parse(&column.data_type)
                .is_ok_and(|kind| kind.link_target().is_some())
                || super::data::parse_projection_type(&column.data_type).is_some() {
                let mode = if column.overridable {
                    format!("{}, overridable", column.link_mode.label())
                } else {
                    column.link_mode.label().to_string()
                };
                if option.is_empty() { mode } else { format!("{option}, {mode}") }
            } else {
                option
            };
            let option = column.ledger_postings.iter().fold(option, |option, posting| {
                let posts = format!("→ {}.{}", posting.link_column, posting.target_column);
                if option.is_empty() { posts } else { format!("{option}, {posts}") }
            });
            // Display columns are numbered, not ticked: the order they were
            // chosen in is the order they are shown in.
            let display_mark = state
                .row_display_position(&column.name)
                .map(|position| format!("[{}]", position));
            let mark = if step == AddTableStep::Options {
                display_mark.as_deref().unwrap_or("[ ]")
            } else if column.selected {
                "[*]"
            } else {
                "[ ]"
            };
            rows.push(preview_row(
                theme,
                mark,
                &column.name,
                &column.data_type,
                &option,
                "user",
            ));
            if let Some(conversion) = &column.conversion {
                let name = if conversion.column.is_empty() {
                    let target = state.rate(&conversion.rate_column).map(|rate| rate.target_currency.as_str()).unwrap_or("?");
                    format!("{} in {}", column.name, target)
                } else {
                    conversion.column.clone()
                };
                let read_only = crate::tr!("conversion-read-only");
                let label = format!("{} ({})", crate::tr!("conversion-amount"), conversion.rate_column);
                let options = conversion.ledger_postings.iter().fold(read_only.clone(), |text, posting| {
                    format!("{text} → {}.{}", posting.link_column, posting.target_column)
                });
                rows.push(preview_row(theme, "", &name, "money", &options, &label));
                rows.push(preview_row(theme, "", &format!("{name} conversion"), "link(conversions)", &format!("{read_only}, COPIED"), &crate::tr!("conversion-proof")));
            }
        }
    }

    rows.push(preview_row(
        theme,
        "",
        "created_at",
        "TIMESTAMPTZ",
        "current time",
        "system",
    ));
    rows
}

fn preview_row<'a>(
    theme: &Theme,
    sel: &str,
    column: &str,
    data_type: &str,
    option: &str,
    source: &str,
) -> Row<'a> {
    Row::new(vec![
        Cell::from(sel.to_string()),
        Cell::from(column.to_string()),
        Cell::from(data_type.to_string()),
        Cell::from(option.to_string()),
        Cell::from(source.to_string()),
    ])
    .style(theme.text)
}

fn render_buttons(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddTablePageState,
    focus_query: &FocusQuery,
) {
    let buttons: Vec<(AddTableButton, &str)> = match state.state().step {
        AddTableStep::Columns => vec![
            (AddTableButton::Continue, " Continue "),
            (AddTableButton::DeleteColumn, " Delete column "),
            (AddTableButton::Cancel, " Cancel "),
        ],
        AddTableStep::Options => vec![
            (AddTableButton::Back, " Back "),
            (AddTableButton::Save, " Save "),
            (AddTableButton::Cancel, " Cancel "),
        ],
    };

    let mut constraints = buttons
        .iter()
        .map(|(_, label)| Constraint::Length((label.len() as u16).max(14) + 4))
        .collect::<Vec<_>>();
    constraints.push(Constraint::Min(0));
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    for (index, (button, label)) in buttons.iter().enumerate() {
        render_button(
            f,
            chunks[index],
            label,
            focus_query.is_focused(&FocusTarget::Button((*button).into())),
            theme,
        );
    }
}

fn table_header<const N: usize>(labels: [String; N], theme: &Theme) -> Row<'static> {
    Row::new(
        labels
            .into_iter()
            .map(|label| Cell::from(label).style(theme.text)),
    )
    .height(1)
}

fn row_highlight_style(theme: &Theme) -> Style {
    theme.selection
}

fn section_has_focus(focus_query: &FocusQuery, section_id: tui_pages::SectionId) -> bool {
    matches!(
        focus_query.current,
        Some(FocusTarget::Section(section)) if section == section_id
    ) || matches!(
        focus_query.current,
        Some(FocusTarget::SectionItem { section, .. }) if section == section_id
    )
}
