// src/utils/navigation.rs

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDir {
    Forward,
    Backward,
}

/// Generic focus mover for local UI state that is not handled by tui-pages.
#[inline]
pub fn move_focus<T: Copy + Eq>(order: &[T], current: &mut T, dir: NavDir) -> bool {
    if order.is_empty() {
        return false;
    }
    if let Some(pos) = order.iter().position(|k| *k == *current) {
        match dir {
            NavDir::Backward => {
                if pos > 0 {
                    *current = order[pos - 1];
                    return true;
                }
            }
            NavDir::Forward => {
                if pos + 1 < order.len() {
                    *current = order[pos + 1];
                    return true;
                }
            }
        }
    }
    false
}
