//! The last row of a form and of Give work (UI §4.4.1, §4.5): a hint at the left where it
//! fits, then two buttons.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use super::form::{FOCUS, Line, TEXT_X};
use super::{fg, hits};
use crate::format::width;
use crate::input::Action;
use crate::theme::Palette;

/// Cells between the two buttons.
const BETWEEN: u16 = 2;

/// A button.
pub(super) struct Button {
    pub(super) label: String,
    pub(super) focused: bool,
    /// A disabled button is muted.
    pub(super) enabled: bool,
    /// What a click on it presses.
    pub(super) keys: Vec<Action>,
}

/// Draws the row on `line`, `margin` free cells after its buttons.
pub(super) fn draw(
    buf: &mut Buffer,
    line: Line,
    margin: u16,
    (hint, color): (&str, Color),
    buttons: [Button; 2],
    p: &Palette,
) {
    let total = buttons.iter().map(|b| cells(&b.label)).sum::<u16>() + BETWEEN;
    let end = line.right.saturating_sub(margin);
    let Some(start) = end.checked_sub(total) else {
        return;
    };
    let mut x = start.max(line.x0 + 1);
    let left = line.x0 + TEXT_X;
    if left + cells(hint) < x {
        line.put(left, hint, fg(color), buf);
    }
    for b in buttons {
        let style = if !b.enabled {
            fg(p.fg_muted)
        } else if b.focused {
            p.selected().fg(p.fg)
        } else {
            fg(p.fg)
        };
        let area = Rect {
            x,
            y: line.y,
            width: cells(&b.label),
            height: 1,
        };
        hits::record(area, b.keys);
        if b.focused {
            line.put(x - 1, FOCUS, fg(p.border_focus), buf);
        }
        x = line.put(x, &b.label, style, buf) + BETWEEN;
    }
}

fn cells(s: &str) -> u16 {
    u16::try_from(width(s)).unwrap_or(u16::MAX)
}
