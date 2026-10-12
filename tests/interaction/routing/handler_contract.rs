//! Page declarations supply typed activation to the shared runtime.
use crate::common::app_state;
use client::buffer::AppView;
use client::focus_manager::{Control, FocusTarget};
use client::interaction::action::ResolvedAction;
use client::navigation::Router;

#[test]
fn every_visible_button_has_its_own_activation() {
    let state = app_state();
    let mut router = Router::new();
    for view in [
        AppView::Intro,
        AppView::Auth,
        AppView::Login,
        AppView::Register,
        AppView::Admin,
        AppView::NonAdmin,
        AppView::AddTable {
            profile_name: "books".into(),
        },
    ] {
        router.load(&view);
        let spec = router.current.page_spec(&state);
        for target in &spec.focus_targets {
            if let FocusTarget::Button(control @ Control::Button(button)) = target {
                assert_eq!(
                    spec.button_action(control),
                    Some(&ResolvedAction::Activate(*button))
                );
            }
        }
    }
}

#[test]
fn page_declaration_preserves_interleaved_editor_and_button_order() {
    use client::pages::add_table::state::{AddTableButton, AddTablePageState, AddTableSection};
    let page = AddTablePageState::new("books".into());
    let spec = page.page_spec();
    let column_button = FocusTarget::Button(AddTableButton::AddColumn.into());
    let position = spec
        .focus_targets
        .iter()
        .position(|target| *target == column_button)
        .unwrap();
    assert!(position > 0);
    assert!(matches!(
        spec.focus_targets[position - 1],
        FocusTarget::Component(_)
    ));
    assert_eq!(
        spec.focus_targets[position + 1],
        FocusTarget::Section(AddTableSection::Columns.id())
    );
    assert_eq!(
        spec.focus_targets[position + 2],
        FocusTarget::Button(AddTableButton::Continue.into())
    );
    assert_eq!(
        spec.button_action(&AddTableButton::AddColumn.into()),
        Some(&ResolvedAction::Activate(AddTableButton::AddColumn.into()))
    );
}

#[test]
fn runtime_section_counts_follow_page_data_and_clamp_selection() {
    use client::executor::handler::ActionHandler;
    use client::modes::handlers::event::EventHandler;
    use client::navigation::Page;
    use client::pages::widgets::ActivePageWidgets;
    let config = toml::from_str("").unwrap();
    let mut handler = EventHandler::with_initial_view(&config, "", AppView::NonAdmin).unwrap();
    let mut router = Router::new();
    router.load(&AppView::NonAdmin);
    let mut state = app_state();
    let Page::NonAdmin(page) = &mut router.current else {
        panic!("non-admin page")
    };
    page.profiles = vec!["first".into(), "second".into()];
    let selection = page
        .handle_action(
            &state,
            &FocusTarget::Section(tui_pages::SectionId(0)),
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .unwrap();
    assert_eq!(selection.routing, tui_pages::ActionRouting::Continue);
    handler
        .tui
        .refresh_page(&ActivePageWidgets::new(&mut state, &mut router, None));
    handler
        .tui
        .focus
        .set_focus(FocusTarget::Section(tui_pages::SectionId(0)));
    handler.tui.focus.activate();
    handler.tui.focus.next();
    assert_eq!(
        handler.tui.focus.current(),
        Some(FocusTarget::SectionItem {
            section: tui_pages::SectionId(0),
            item: 1
        })
    );
    let Page::NonAdmin(page) = &mut router.current else {
        panic!("non-admin page")
    };
    page.profiles.truncate(1);
    handler
        .tui
        .refresh_page(&ActivePageWidgets::new(&mut state, &mut router, None));
    assert_eq!(
        handler.tui.focus.current(),
        Some(FocusTarget::SectionItem {
            section: tui_pages::SectionId(0),
            item: 0
        })
    );
    let Page::NonAdmin(page) = &mut router.current else {
        panic!("non-admin page")
    };
    page.profiles.clear();
    handler
        .tui
        .refresh_page(&ActivePageWidgets::new(&mut state, &mut router, None));
    handler.tui.focus.activate();
    assert_eq!(
        handler.tui.focus.current(),
        Some(FocusTarget::Section(tui_pages::SectionId(0)))
    );
}

#[test]
fn admin_section_entry_keeps_the_missing_table_guard() {
    use client::executor::action::AppAction;
    use client::executor::handler::ActionHandler;
    use client::pages::admin::admin::state::{AdminSection, AdminState};
    let mut page = AdminState::default();
    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Section(AdminSection::Columns.id()),
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .unwrap();
    assert_eq!(result.routing, tui_pages::ActionRouting::Handled);
    assert!(matches!(
        result.effects.as_slice(),
        [AppAction::ShowDialog { .. }]
    ));
}

#[test]
fn auth_page_declares_only_controls_for_the_current_session() {
    use client::pages::auth::{AuthButton, AuthPageState};
    let mut state = app_state();
    let page = AuthPageState;
    assert!(
        page.page_spec(&state)
            .button_action(&AuthButton::Security.into())
            .is_none()
    );
    state.auth_state.auth_token = Some("test-session".into());
    assert!(
        page.page_spec(&state)
            .button_action(&AuthButton::Security.into())
            .is_some()
    );
}
