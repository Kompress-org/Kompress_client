// src/movement/actions.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementAction {
    Next,
    Previous,
    Up,
    Down,
    Left,
    Right,
    Select,
    Esc,
}
