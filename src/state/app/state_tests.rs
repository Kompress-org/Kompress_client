mod tests {
    use super::CommandBarState;

    fn command_bar() -> CommandBarState {
        CommandBarState::default()
    }

    #[test]
    fn command_history_restores_the_draft_after_newest_entry() {
        let mut command_bar = command_bar();
        command_bar.input_mut().set_text("write");
        assert_eq!(command_bar.submit(), "write");
        command_bar.input_mut().set_text("theme gruvbox");
        assert_eq!(command_bar.submit(), "theme gruvbox");
        command_bar.input_mut().set_text("draft");

        assert!(command_bar.history_previous());
        assert_eq!(command_bar.text(), "theme gruvbox");
        assert!(command_bar.history_previous());
        assert_eq!(command_bar.text(), "write");
        assert!(command_bar.history_next());
        assert_eq!(command_bar.text(), "theme gruvbox");
        assert!(command_bar.history_next());
        assert_eq!(command_bar.text(), "draft");
    }
}
