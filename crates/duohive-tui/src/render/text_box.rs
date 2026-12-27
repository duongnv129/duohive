//! The text box (UI §4.4.3): the shared text editor in a border with its title and its
//! counter of lines and words, as forms, Give work and first-run setup all draw it.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::form::FOCUS;
use super::{fg, hits, put};
use crate::format::width;
use crate::input::Action;
use crate::text_editor::{DISCARD_QUESTION, TextEditor};
use crate::theme::Palette;

/// The fewest rows of text a box shows.
pub(super) const MIN_ROWS: usize = 3;
/// The fewest it shows while it is written in and its form scrolls.
pub(super) const FOCUSED_ROWS: usize = 10;
/// The rows of its border.
pub(super) const BORDER_ROWS: usize = 2;
/// The border and one cell of padding, on each side of the text.
const SIDE: u16 = 2;
/// Border cells after the counter.
const AFTER_COUNT: usize = 4;

/// A box to draw.
pub(super) struct TextBox<'a> {
    /// What the text is.
    pub(super) title: &'a str,
    pub(super) editor: &'a TextEditor,
    /// The cursor is in it.
    pub(super) focused: bool,
}

/// Which part of a box is on screen.
#[derive(Clone, Copy, Debug)]
pub(super) struct Part {
    /// The cells it is drawn in.
    pub(super) cells: Rect,
    /// Rows of the box above them, scrolled out of view.
    pub(super) above: u16,
    /// Rows of the whole box, border included.
    pub(super) rows: u16,
}

/// The cells of the text in a box drawn at `frame`.
pub(super) fn text_area(frame: Rect) -> Rect {
    Rect {
        x: frame.x.saturating_add(SIDE),
        y: frame.y.saturating_add(1),
        width: text_cells(frame.width),
        height: frame.height.saturating_sub(2),
    }
}

/// Cells of text in a box this wide.
pub(super) fn text_cells(box_width: u16) -> u16 {
    box_width.saturating_sub(2 * SIDE)
}

/// Rows of text for `editor` in a box `cells` wide inside, where the screen leaves `room`.
pub(super) fn rows_for(editor: &TextEditor, cells: u16, room: usize) -> usize {
    editor
        .total_rows(usize::from(cells))
        .max(MIN_ROWS)
        .min(room)
        .max(1)
}

/// Draws a box; returns the cursor's cell when it is focused and on screen.
pub(super) fn draw(buf: &mut Buffer, part: Part, b: &TextBox, p: &Palette) -> Option<Position> {
    let (cells, w) = (part.cells, part.cells.width);
    let text = text_area(Rect {
        height: part.rows,
        ..cells
    });
    if text.width == 0 || text.height == 0 {
        return None;
    }
    let shown = if b.focused {
        b.editor.shown(text)
    } else {
        b.editor.at_rest(text)
    };
    let border = fg(if b.focused { p.border_focus } else { p.border });
    let room = usize::from(w);
    let mut cursor = None;
    for (k, y) in (part.above..part.rows).zip(cells.y..cells.bottom()) {
        if k == 0 {
            put(buf, cells.x, y, &edge("┌", "┐", room), room, border);
            put(
                buf,
                cells.x + SIDE,
                y,
                &format!(" {} ", b.title),
                room.saturating_sub(4),
                fg(p.fg),
            );
            if b.focused {
                put(buf, cells.x.saturating_sub(1), y, FOCUS, 1, border);
            }
        } else if k + 1 == part.rows {
            put(buf, cells.x, y, &edge("└", "┘", room), room, border);
            let count = if b.focused {
                let words = words(b.editor.words());
                Some(format!(
                    " line {} of {} · {words} ",
                    shown.line, shown.total
                ))
            } else {
                let hidden = shown.total.saturating_sub(shown.rows.len());
                at_rest(hidden, b.editor.words())
            };
            if let Some(c) = count
                && let Some(from) = room.checked_sub(width(&c) + AFTER_COUNT)
            {
                let x = cells.x + u16::try_from(from).unwrap_or(0);
                put(buf, x, y, &c, room - from, fg(p.fg_muted));
            }
        } else {
            let row = usize::from(k - 1);
            put(buf, cells.x, y, "│", 1, border);
            put(buf, cells.right() - 1, y, "│", 1, border);
            if let Some(line) = shown.rows.get(row) {
                put(buf, text.x, y, line, usize::from(text.width), fg(p.fg));
            }
            if b.focused && row == shown.cursor.0 {
                let x = text.x + u16::try_from(shown.cursor.1).unwrap_or(0);
                cursor = Some(Position::new(x, y));
            }
        }
    }
    cursor
}

/// `… +12 lines · 164 words`: the rows a box at rest leaves out, if any, and its words;
/// nothing for an empty box.
fn at_rest(hidden: usize, count: usize) -> Option<String> {
    let words = words(count);
    match (hidden, count) {
        (0, 0) => None,
        (0, _) => Some(format!(" {words} ")),
        (1, _) => Some(format!(" … +1 line · {words} ")),
        (n, _) => Some(format!(" … +{n} lines · {words} ")),
    }
}

fn words(count: usize) -> String {
    match count {
        1 => "1 word".to_owned(),
        n => format!("{n} words"),
    }
}

/// A border's top or bottom, `room` cells wide.
fn edge(from: &str, to: &str, room: usize) -> String {
    format!("{from}{}{to}", "─".repeat(room.saturating_sub(2)))
}

/// Asks before written text is dropped; a click on an answer gives it.
pub(super) fn draw_question(buf: &mut Buffer, at: Position, room: usize, p: &Palette) {
    put(buf, at.x, at.y, DISCARD_QUESTION, room, fg(p.attention));
    for (label, key) in [("y discard", 'y'), ("n keep editing", 'n')] {
        let Some(from) = DISCARD_QUESTION
            .find(label)
            .map(|i| width(&DISCARD_QUESTION[..i]))
        else {
            continue;
        };
        let cells = width(label).min(room.saturating_sub(from));
        let area = Rect {
            x: at.x + u16::try_from(from).unwrap_or(0),
            y: at.y,
            width: u16::try_from(cells).unwrap_or(0),
            height: 1,
        };
        hits::record(area, vec![Action::Char(key)]);
    }
}
