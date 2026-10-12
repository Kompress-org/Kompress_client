use super::login::{LoginConnection, Status};
use crate::buffer::AppView;
use crate::components::{Pane, render_button};
use crate::config::colors::themes::Theme;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{ClientPageSpec, FocusQuery, FocusTarget};
use crate::interaction::action::ResolvedAction;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Modifier,
    text::Line,
    widgets::{Paragraph, Wrap},
};

tui_pages::define_buttons!(WelcomeButton { Retry, Connections });

#[derive(Debug, Default)]
pub struct WelcomePage {
    pub(crate) connection: LoginConnection,
}

impl WelcomePage {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        ClientPageSpec::new()
            .button(
                WelcomeButton::Retry.into(),
                ResolvedAction::Activate(WelcomeButton::Retry.into()),
            )
            .button(
                WelcomeButton::Connections.into(),
                ResolvedAction::Activate(WelcomeButton::Connections.into()),
            )
    }
}

impl ActionHandler for WelcomePage {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        _focus: &FocusTarget,
        _action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        Ok(PageOutcome::continue_routing())
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        match button {
            crate::focus_manager::PageButton::Welcome(WelcomeButton::Retry) => {
                self.connection.retry();
                Ok(PageOutcome::none())
            }
            crate::focus_manager::PageButton::Welcome(WelcomeButton::Connections) => Ok(
                crate::executor::handler::app(AppAction::Navigate(AppView::Connections)),
            ),
            _ => Ok(PageOutcome::continue_routing()),
        }
    }
}

impl WelcomePage {
    pub fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme, focus: &FocusQuery) {
        let columns = Layout::horizontal([
            Constraint::Min(0),
            Constraint::Length(area.width.min(72)),
            Constraint::Min(0),
        ])
        .split(area);
        let rows = Layout::vertical([
            Constraint::Length(4),
            Constraint::Length(10),
            Constraint::Min(0),
        ])
        .split(columns[1]);
        frame.render_widget(
            Paragraph::new(vec![
                Line::styled("komp_ac", theme.muted),
                Line::styled("Server connection", theme.text.add_modifier(Modifier::BOLD)),
                Line::styled("The app opens once connected.", theme.muted),
            ]),
            rows[0],
        );
        let block = Pane::new("Server").block(theme);
        let inner = block.inner(rows[1]);
        frame.render_widget(block, rows[1]);
        let server_rows =
            Layout::vertical([Constraint::Min(0), Constraint::Length(3)]).split(inner);
        let (status, style, hint) = match self.connection.status {
            Status::Ready => ("Connected", theme.success, ""),
            Status::Choose => (
                "Not connected",
                theme.warning,
                "Choose a server with Change server.",
            ),
            Status::Unavailable => (
                "Not connected",
                theme.error,
                "Retry or choose another server.",
            ),
            Status::IdentityChanged => ("Not connected — server changed", theme.warning, ""),
            Status::Initial | Status::Checking => ("Connecting…", theme.text, ""),
        };
        let mut lines = vec![Line::styled(status, style.add_modifier(Modifier::BOLD))];
        if let Some(server) = &self.connection.connection {
            lines.push(Line::styled(
                server.name.clone(),
                theme.text.add_modifier(Modifier::BOLD),
            ));
            lines.push(Line::styled(server.endpoint.clone(), theme.muted));
        }
        if !hint.is_empty() {
            lines.push(Line::from(hint));
        }
        if !self.connection.error.is_empty() {
            lines.push(Line::from(self.connection.error.as_str()));
        }
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: true })
                .style(theme.text),
            server_rows[0],
        );
        let buttons = Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(server_rows[1]);
        render_button(
            frame,
            buttons[0],
            "Retry",
            focus.is_focused(&FocusTarget::Button((WelcomeButton::Retry).into())),
            theme,
        );
        render_button(
            frame,
            buttons[1],
            "Change server",
            focus.is_focused(&FocusTarget::Button((WelcomeButton::Connections).into())),
            theme,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executor::handler::tests::PageOutcomeExt as _;

    #[test]
    fn welcome_has_only_two_connection_controls() {
        let mut page = WelcomePage::default();
        assert_eq!(
            page.page_spec().focus_targets,
            vec![
                FocusTarget::Button((WelcomeButton::Retry).into()),
                FocusTarget::Button((WelcomeButton::Connections).into())
            ]
        );
        assert!(matches!(
            page.handle_button(WelcomeButton::Connections.into())
                .unwrap()
                .app_action(),
            Some(AppAction::Navigate(AppView::Connections))
        ));
        assert!(
            page.handle_button(crate::pages::login::LoginButton::Login.into())
                .unwrap()
                .app_action()
                .is_none()
        );
    }

    #[test]
    fn welcome_and_login_have_separate_page_models() {
        let mut router = crate::navigation::Router::new();
        router.load(&AppView::Welcome);
        assert_eq!(router.current_as_view(), AppView::Welcome);
        assert!(matches!(
            &router.current,
            crate::navigation::Page::Welcome(_)
        ));
        router.load(&AppView::Login);
        assert_eq!(router.current_as_view(), AppView::Login);
        assert!(matches!(&router.current, crate::navigation::Page::Login(_)));
        router.load(&AppView::Intro);
        assert!(matches!(&router.current, crate::navigation::Page::Intro(_)));
    }
}
