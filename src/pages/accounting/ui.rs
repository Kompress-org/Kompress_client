use super::state::{AccountingPage, FormMode};
use crate::config::colors::themes::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    widgets::Paragraph,
};
use tui_pages::canvas::{
    CanvasDisplayOptions, render_canvas_with_options, render_canvas_with_options_without_cursor,
};

pub fn render(frame: &mut Frame, area: Rect, page: &AccountingPage, theme: &Theme, focused: bool) {
    let chunks = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(area);
    let title = if let Some(review) = &page.review {
        review.document.title.clone()
    } else {
        page.title()
    };
    let header = Layout::horizontal([Constraint::Min(0), Constraint::Length(12)]).split(chunks[0]);
    frame.render_widget(Paragraph::new(title).style(theme.text), header[0]);
    if page.mode == FormMode::Period {
        let position = page
            .periods
            .iter()
            .position(|period| Some(period.id) == page.selected_id)
            .map(|index| format!("{}/{}", index + 1, page.periods.len()))
            .unwrap_or_else(|| "0/0".into());
        frame.render_widget(
            Paragraph::new(position)
                .alignment(Alignment::Right)
                .style(theme.text),
            header[1],
        );
        if page.periods.is_empty() {
            frame.render_widget(
                Paragraph::new("No periods. Use :accounting new-period to create one.")
                    .style(theme.muted),
                chunks[1],
            );
            return;
        }
    }
    if let Some(review) = &page.review {
        review.document.render_table(frame, chunks[1], theme);
        return;
    }
    let options = CanvasDisplayOptions {
        max_input_width: None,
        wrap_active_field: true,
        ..Default::default()
    };
    if focused {
        render_canvas_with_options(frame, chunks[1], &page.editor, &theme.styles, options);
    } else {
        render_canvas_with_options_without_cursor(
            frame,
            chunks[1],
            &page.editor,
            &theme.styles,
            options,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::accounting::{model::Period, state::Permissions};
    use common::proto::kompress::accounting::{
        AccountingPeriod, AccountingPeriodStatus, AccountingPeriodType, ProfileApproval,
    };

    #[test]
    fn period_page_keeps_title_position_and_fields_without_dashboard_panels() {
        let period = Period::try_from(AccountingPeriod {
            id: 1,
            profile_name: "Company A".into(),
            period_start: "2026-01-01".into(),
            period_end: "2026-01-31".into(),
            status: AccountingPeriodStatus::Open as i32,
            period_type: AccountingPeriodType::Month as i32,
            ..Default::default()
        })
        .unwrap();
        let page = AccountingPage::new(
            "Company A".into(),
            vec![period],
            ProfileApproval::default(),
            Permissions::default(),
        );
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
        let theme = Theme::from_theme_manager(&tui_pages::ThemeManager::default_search_paths(
            std::path::PathBuf::from("/nonexistent"),
        ));
        terminal
            .draw(|frame| render(frame, frame.area(), &page, &theme, true))
            .unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        for expected in [
            "Company A / periods",
            "1/1",
            "Type",
            "Start",
            "End",
            "Status",
            "Predecessor",
            "2026-01-01",
        ] {
            assert!(text.contains(expected), "Missing {expected}");
        }
        assert!(!text.contains("Trial balance"));
        assert!(!text.contains("Generate accounting transfer"));
    }
}
