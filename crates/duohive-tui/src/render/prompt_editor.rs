//! Drawing the shared text editor, and the prompt editor around it (UI §4.4.3).

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::form::{Line, draw_stacked, panel};
use super::{fg, hits, put};
use crate::format::width;
use crate::forms::{PromptEditor, editor_layout};
use crate::input::Action;
use crate::text_editor::{DISCARD_QUESTION, TextEditor};
use crate::theme::Palette;

/// The editor's keys.
const EDITOR_HINT: &str = "enter new line · ctrl+s done · esc cancel";

/// What the keys do now, in the editor and in the footer.
pub(super) fn hint(e: &PromptEditor) -> &'static str {
    if e.asking() {
        DISCARD_QUESTION
    } else {
        EDITOR_HINT
    }
}

/// Draws a text editor's rows in `area`; returns the cursor's cell.
pub(super) fn draw_text(buf: &mut Buffer, area: Rect, e: &TextEditor, p: &Palette) -> Position {
    let shown = e.shown(area);
    let room = usize::from(area.width);
    for (row, y) in shown.rows.iter().zip(area.y..area.bottom()) {
        put(buf, area.x, y, row, room, fg(p.fg));
    }
    let (row, col) = shown.cursor;
    Position {
        x: area.x + u16::try_from(col).unwrap_or(0),
        y: area.y + u16::try_from(row).unwrap_or(0),
    }
}

/// Draws the editor over `area`, under the read-only `stacked` prompts; returns the cursor's
/// cell, or `None` while it asks its question or has no room for text.
pub(super) fn draw(
    buf: &mut Buffer,
    area: Rect,
    stacked: &[(String, Option<String>)],
    e: &PromptEditor,
    p: &Palette,
) -> Option<Position> {
    let layout = editor_layout(area, stacked.len());
    let (frame, text) = (layout.frame, layout.text);
    panel(buf, frame, e.title(), p);
    if text.is_empty() {
        return None;
    }
    let level_w = stacked.iter().map(|(l, _)| width(l)).max().unwrap_or(0);
    for ((level, prompt), y) in stacked.iter().zip(frame.y + 1..) {
        let line = Line {
            x0: frame.x,
            y,
            right: text.right(),
        };
        draw_stacked(buf, line, level, prompt.as_deref(), level_w, p);
    }
    let room = usize::from(text.width);
    if !stacked.is_empty() {
        let rule = "─".repeat(room);
        put(buf, text.x, text.y - 1, &rule, room, fg(p.fg_muted));
    }
    let at = draw_text(buf, text, e.text_editor(), p);

    let shown = e.shown(text);
    let count = format!("line {} of {}", shown.line, shown.total);
    let cells = u16::try_from(width(&count)).unwrap_or(u16::MAX);
    let x = text.right().saturating_sub(cells).max(text.x);
    put(buf, x, text.bottom(), &count, room, fg(p.fg_muted));
    draw_hint(buf, Position::new(text.x, text.bottom() + 1), room, e, p);
    (!e.asking()).then_some(at)
}

/// The keys, or the question.
fn draw_hint(buf: &mut Buffer, at: Position, room: usize, e: &PromptEditor, p: &Palette) {
    let hint = hint(e);
    if e.asking() {
        draw_question(buf, at, room, p);
        return;
    }
    put(buf, at.x, at.y, hint, room, fg(p.fg_muted));
    let keys = [("ctrl+s done", Action::Save), ("esc cancel", Action::Esc)];
    record_keys(at, room, hint, keys);
}

/// Asks before written text is dropped; a click on an answer gives it.
pub(super) fn draw_question(buf: &mut Buffer, at: Position, room: usize, p: &Palette) {
    put(buf, at.x, at.y, DISCARD_QUESTION, room, fg(p.attention));
    let keys = [
        ("y discard", Action::Char('y')),
        ("n keep editing", Action::Char('n')),
    ];
    record_keys(at, room, DISCARD_QUESTION, keys);
}

/// Makes each key named in `hint`, drawn at `at`, clickable.
fn record_keys(at: Position, room: usize, hint: &str, keys: [(&str, Action); 2]) {
    for (label, key) in keys {
        let Some(from) = hint.find(label).map(|i| width(&hint[..i])) else {
            continue;
        };
        let cells = width(label).min(room.saturating_sub(from));
        let area = Rect {
            x: at.x + u16::try_from(from).unwrap_or(u16::MAX),
            y: at.y,
            width: u16::try_from(cells).unwrap_or(0),
            height: 1,
        };
        hits::record(area, vec![key]);
    }
}
