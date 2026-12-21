mod tests {
    use super::*;
    use common::proto::kompress::search2::search2_response::Hit;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use tui_pages::{
        ActionContext, ActionOutcome, FocusTarget, PageSpec, RuntimeContext,
        CanvasHooks, PageFn, TuiActionHandler, TuiApplication, TuiPages,
    };

    impl tui_pages::canvas::CanvasWidgetState for FormGridState {
        fn canvas_textinput_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&dyn CanvasTextInputHost> {
            (focus_index == crate::focus_manager::GRID_INPUT).then_some(&self.cell_input as &dyn CanvasTextInputHost)
        }

        fn canvas_textinput(&mut self, focus_index: tui_pages::ComponentId) -> Option<&mut dyn CanvasTextInputHost> {
            (focus_index == crate::focus_manager::GRID_INPUT).then_some(&mut self.cell_input as &mut dyn CanvasTextInputHost)
        }

        fn canvas_textinput_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
            (focus_index == crate::focus_manager::GRID_INPUT).then_some(&self.editing)
        }

        fn canvas_textinput_entered(&mut self, focus_index: tui_pages::ComponentId) -> Option<&mut bool> {
            (focus_index == crate::focus_manager::GRID_INPUT).then_some(&mut self.editing)
        }
    }

    struct GridApplication;

    impl TuiApplication for GridApplication {
        type View = ();
        type Action = ();
        type Control = ();
        type Modal = ();
        type Pages = PageFn<Self, FormGridState>;
        type Handler = GridHandler;
        type Hooks = CanvasHooks;
        type PaneState = ();
    }

    struct GridHandler;

    impl TuiActionHandler<GridApplication, FormGridState> for GridHandler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: (),
            _ctx: ActionContext<GridApplication>,
            _state: &mut FormGridState,
            _runtime: RuntimeContext<'_, GridApplication>,
        ) -> Result<ActionOutcome<GridApplication>, Self::Error> {
            Ok(ActionOutcome::none())
        }
    }

    fn grid_page(_view: &(), _grid: &FormGridState, _focus: Option<&FocusTarget>) -> PageSpec<GridApplication> {
        PageSpec::new().target(FocusTarget::Component(crate::focus_manager::GRID_INPUT))
    }

    fn field(key: &str, label: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: label.to_string(),
            display_name: label.to_string(),
            data_key: key.to_string(),
            field_type: common::field_type::FieldType::Text,
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    fn form(fields: Vec<FieldDefinition>) -> FormState {
        FormState::new("sales".to_string(), "invoices".to_string(), fields)
    }

    #[test]
    fn waiting_grid_cells_never_expose_partial_money_as_a_value_or_an_edit() {
        use common::proto::kompress::tables_data::{FieldState, ValueState};
        let response = Search2Response {
            hits: vec![Hit {
                id: 21,
                content_json: r#"{"Paid":"0.00"}"#.into(),
                field_states: [("Paid".into(), FieldState {
                    state: ValueState::Waiting.into(),
                    reason: "Missing rate".into(),
                    source_table: "Payments".into(),
                    source_id: 17,
                    ..Default::default()
                })].into_iter().collect(),
                ..Default::default()
            }],
            total_count: 1,
        };
        let grid = FormGridState::from_response(&form(vec![field("Paid", "Paid")]), response);
        assert!(grid.displayed_value(0, 0).contains("Missing rate"));
        assert!(grid.displayed_value(0, 0).contains("Payments #17"));
        assert_eq!(grid.rows[0].values[0], "");
        assert_eq!(grid.dirty_row_count(), 0);
    }

    #[test]
    fn response_rows_follow_form_column_order() {
        let response = Search2Response {
            hits: vec![Hit {
                id: 42,
                content_json: r#"{"customer":"Acme","number":"INV-42","Invoice lines":17}"#.to_string(),
                ..Default::default()
            }],
            total_count: 1,
        };
        let mut form = form(vec![
            field("number", "Invoice no."),
            field("customer", "Customer"),
        ]);
        form.refresh_child_references("sales", &[
            common::proto::kompress::table_structure::TableColumn {
                name: "Invoice lines".into(),
                field_type: common::field_type::FieldType::ChildReference.to_string(),
                child_reference: Some(common::proto::kompress::table_definition::ChildReferenceDefinition {
                    profile_name: "sales".into(), table_name: "lines".into(), link_column: "invoice_id".into(),
                }),
                ..Default::default()
            },
        ], &Default::default()).unwrap();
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
                    states: HashMap::new(),
                    id: 1,
                    values: vec!["one".to_string()],
                    baseline_values: vec!["one".to_string()],
                },
                FormGridRow {
                    states: HashMap::new(),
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
            row_viewport: Default::default(),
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
                states: HashMap::new(),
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
            row_viewport: Default::default(),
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
        let mut tui = TuiPages::<GridApplication>::builder((), grid_page, GridHandler)
            .canvas_textinput_widget(crate::focus_manager::GRID_INPUT)
            .build();
        tui.refresh_page(&grid);

        tui.handle_key(
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            &mut grid,
        )
        .unwrap();
        tui.handle_key(
            KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE),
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
