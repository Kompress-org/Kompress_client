// src/movement/actions.rs


// TODO DELETE DEPRECACY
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
