use crate::components::Pane;
use crate::config::colors::themes::Theme;
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule_picker::data::{RuleTemplate, RuleVisualKind};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

include!("rule_preview/render.rs");
include!("rule_preview/examples.rs");
include!("rule_preview/graphics.rs");
