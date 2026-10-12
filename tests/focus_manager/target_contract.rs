//! Client mode policy over native tui-pages focus targets.
use client::focus_manager::target::mode_hint;
use client::focus_manager::{Control, FocusTarget, KeyMode, ModeHint};
use client::pages::login::LoginButton;

#[test]
fn focus_modes_preserve_canvas_and_overlay_input_scopes() {
    for target in [
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::InternalComponent(tui_pages::ComponentId(0)),
    ] {
        assert_eq!(
            mode_hint(&target),
            ModeHint::Canvas(&[KeyMode::Common, KeyMode::Global])
        );
    }
    for (control, modes) in [
        (Control::CommandBar, vec![KeyMode::Command]),
        (
            Control::FindFilePalette,
            vec![KeyMode::Palette, KeyMode::Command],
        ),
        (Control::Picker, vec![KeyMode::Picker]),
        (
            Control::SearchPalette,
            vec![KeyMode::General, KeyMode::Global],
        ),
        (Control::Sidebar, vec![KeyMode::General, KeyMode::Global]),
    ] {
        let ModeHint::Stack(actual) = mode_hint(&FocusTarget::Overlay(control)) else {
            panic!("overlay mode")
        };
        assert_eq!(actual, modes.as_slice());
    }
    for target in [
        FocusTarget::Button(LoginButton::Login.into()),
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::SectionItem {
            section: tui_pages::SectionId(0),
            item: 1,
        },
        FocusTarget::ModalItem(0),
    ] {
        assert_eq!(
            mode_hint(&target),
            ModeHint::Stack(&[KeyMode::General, KeyMode::Global])
        );
    }
}

#[test]
fn client_controls_use_native_framework_focus_without_conversion() {
    let target: tui_pages::FocusTarget<Control> = FocusTarget::Button(LoginButton::Login.into());
    let mut focus = tui_pages::FocusManager::<Control, ()>::new();
    focus.register_page(vec![target.clone()]);
    assert_eq!(focus.current(), Some(target));
}
