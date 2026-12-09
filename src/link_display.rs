//! One row of a table, named the way users recognise it.
//!
//! A table nominates display columns (see `row_display_column` in the table
//! definition); their values for a given row, followed by the row id, identify
//! that row in pickers, autocomplete and link fields.
//!
//! The format is uniform — there is no separate "no display column" spelling:
//!
//! ```text
//! Acme s.r.o. 12313-12313:42
//! Acme s.r.o.:42                 // one display column, or the rest are empty
//! :42                            // no display columns, or all of them empty
//! ```
//!
//! The `:{id}` suffix is never dropped: it is the only part guaranteed to
//! identify the row, so width is taken from the display parts instead.

use common::proto::kompress::search::search_response::Hit;
use unicode_width::UnicodeWidthStr;

/// Separator between display parts. Also the width charged for each gap.
const PART_SEPARATOR: &str = " ";

/// Marks a display part that lost characters to the available width.
const ELLIPSIS: &str = "…";

/// The display parts a search hit carries, ready for `link_display`.
///
/// A hit whose display column is `id` has no parts of its own: the id is
/// already the suffix, so repeating it would read `42:42`.
pub fn hit_display_parts(hit: &Hit) -> Vec<String> {
    hit.row_display_values.clone()
}

/// `{part} {part}:{id}`, with empty parts skipped.
///
/// Empty parts are dropped rather than left as gaps, so a row missing its
/// second display column reads the same as a table that never had one.
pub fn link_display(parts: &[String], id: impl std::fmt::Display) -> String {
    let mut label = String::new();
    for part in parts.iter().filter(|part| !part.is_empty()) {
        if !label.is_empty() {
            label.push_str(PART_SEPARATOR);
        }
        label.push_str(part);
    }
    format!("{}:{}", label, id)
}

/// `link_display`, narrowed to `width` display columns.
///
/// `:{id}` is reserved first and always survives; the display parts share what
/// is left. Parts give up space from the last one backwards, since the first
/// display column is the one the table chose as primary. A part that cannot
/// keep at least one character plus its ellipsis is dropped entirely rather
/// than rendered as a lone `…`.
///
/// When even `:{id}` overflows `width` it is still returned in full — a label
/// too wide to fit is more useful than one that cannot identify its row.
pub fn link_display_truncated(
    parts: &[String],
    id: impl std::fmt::Display,
    width: usize,
) -> String {
    let id_suffix = format!(":{}", id);
    let available = width.saturating_sub(id_suffix.width());

    let mut kept: Vec<String> = parts
        .iter()
        .filter(|part| !part.is_empty())
        .cloned()
        .collect();

    // Drop whole parts from the back while the rest cannot fit at all.
    while !kept.is_empty() && joined_width(&kept) > available {
        let last = kept.len() - 1;
        let others = joined_width(&kept[..last]);
        let separator = if last == 0 { 0 } else { PART_SEPARATOR.width() };
        let room = available.saturating_sub(others + separator);

        match truncate_to_width(&kept[last], room) {
            Some(truncated) => {
                kept[last] = truncated;
                break;
            }
            None => {
                kept.pop();
            }
        }
    }

    link_display(&kept, id)
}

fn joined_width(parts: &[String]) -> usize {
    let separators = parts.len().saturating_sub(1) * PART_SEPARATOR.width();
    parts.iter().map(|part| part.width()).sum::<usize>() + separators
}

/// `part` cut to `width` display columns with a trailing ellipsis, or `None`
/// when `width` leaves no room for even one character alongside the ellipsis.
fn truncate_to_width(part: &str, width: usize) -> Option<String> {
    if part.width() <= width {
        return Some(part.to_string());
    }

    let budget = width.checked_sub(ELLIPSIS.width())?;
    if budget == 0 {
        return None;
    }

    let mut truncated = String::new();
    let mut used = 0;
    for character in part.chars() {
        let character_width = character.to_string().width();
        if used + character_width > budget {
            break;
        }
        truncated.push(character);
        used += character_width;
    }

    if truncated.is_empty() {
        return None;
    }
    truncated.push_str(ELLIPSIS);
    Some(truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn display_parts_are_space_separated_and_followed_by_the_id() {
        assert_eq!(
            link_display(&parts(&["Acme s.r.o.", "12313-12313"]), 42),
            "Acme s.r.o. 12313-12313:42"
        );
    }

    #[test]
    fn a_row_without_display_parts_is_named_by_its_id_alone() {
        assert_eq!(link_display(&[], 42), ":42");
        assert_eq!(link_display(&parts(&["", ""]), 42), ":42");
    }

    #[test]
    fn empty_parts_are_skipped_rather_than_left_as_gaps() {
        assert_eq!(
            link_display(&parts(&["Acme s.r.o.", ""]), 42),
            "Acme s.r.o.:42"
        );
        assert_eq!(
            link_display(&parts(&["", "12313-12313"]), 42),
            "12313-12313:42"
        );
    }

    #[test]
    fn a_label_that_fits_is_left_alone() {
        assert_eq!(
            link_display_truncated(&parts(&["Acme s.r.o.", "12313-12313"]), 42, 26),
            "Acme s.r.o. 12313-12313:42"
        );
    }

    #[test]
    fn the_last_part_gives_up_space_before_the_first() {
        assert_eq!(
            link_display_truncated(&parts(&["Acme s.r.o.", "12313-12313"]), 42, 22),
            "Acme s.r.o. 12313-…:42"
        );
    }

    #[test]
    fn a_part_with_no_room_left_is_dropped_instead_of_shown_as_an_ellipsis() {
        let label = link_display_truncated(&parts(&["Acme s.r.o.", "12313-12313"]), 42, 14);
        assert_eq!(label, "Acme s.r.o.:42");
    }

    #[test]
    fn the_first_part_truncates_once_it_is_the_only_one_left() {
        assert_eq!(
            link_display_truncated(&parts(&["Acme s.r.o.", "12313-12313"]), 42, 10),
            "Acme s…:42"
        );
    }

    #[test]
    fn the_id_survives_a_width_that_cannot_hold_any_display_part() {
        assert_eq!(
            link_display_truncated(&parts(&["Acme s.r.o."]), 42, 3),
            ":42"
        );
    }

    #[test]
    fn the_id_is_never_truncated_even_when_it_alone_overflows() {
        assert_eq!(
            link_display_truncated(&parts(&["Acme s.r.o."]), 1234567, 4),
            ":1234567"
        );
    }

    #[test]
    fn truncation_counts_display_width_so_accents_are_not_cut_in_half() {
        // "Žilinská" is 8 display columns but 10 bytes.
        let label = link_display_truncated(&parts(&["Žilinská"]), 42, 9);
        assert_eq!(label, "Žilin…:42");
    }

    #[test]
    fn a_wider_id_reserves_more_room_from_the_display_parts() {
        assert_eq!(
            link_display_truncated(&parts(&["Acme s.r.o."]), 7, 13),
            "Acme s.r.o.:7"
        );
        assert_eq!(
            link_display_truncated(&parts(&["Acme s.r.o."]), 1234567, 13),
            "Acme…:1234567"
        );
    }
}
