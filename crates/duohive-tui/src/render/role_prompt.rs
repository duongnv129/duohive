//! The Role prompt's box in Agent Squad's step (UI §4.3): as tall as its text, up to what
//! the step's other rows leave of the screen. Drawing, keys and the mouse all ask here.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::first_run::{place, tabs_to};
use super::form::TEXT_X;
use super::hits;
use super::text_box::{self, BORDER_ROWS, Part, TextBox};
use crate::first_run::{FirstRun, ROLE_PROMPT};
use crate::input::Action;
use crate::theme::Palette;

/// The step's rows above the box: a blank one and four fields.
const ABOVE: usize = 5;
/// The rows under it: a blank one, the note and the buttons.
const BELOW: usize = 3;

/// Rows of the step that aren't the box's.
fn others(w: &FirstRun) -> usize {
    ABOVE + BELOW + usize::from(w.write_error.is_some())
}

/// The step's rows on `screen`, the box included.
pub(super) fn step_rows(screen: Rect, w: &FirstRun) -> usize {
    others(w) + box_rows(screen, w)
}

/// The box's rows, border included.
fn box_rows(screen: Rect, w: &FirstRun) -> usize {
    let cells = text_box::text_cells(box_width(place(screen, w, 0)));
    let room = usize::from(screen.height).saturating_sub(2 + others(w) + BORDER_ROWS);
    text_box::rows_for(&w.squad.prompt, cells, room) + BORDER_ROWS
}

fn box_width(frame: Rect) -> u16 {
    frame.width.saturating_sub(2 * (1 + TEXT_X))
}

/// The whole box on `screen`, which may end below a screen too small for it.
fn frame(screen: Rect, w: &FirstRun) -> Rect {
    let step = place(screen, w, step_rows(screen, w));
    let above = u16::try_from(1 + ABOVE).unwrap_or(u16::MAX);
    Rect {
        x: step.x.saturating_add(1 + TEXT_X),
        y: step.y.saturating_add(above),
        width: box_width(step),
        height: u16::try_from(box_rows(screen, w)).unwrap_or(u16::MAX),
    }
}

/// The cells the text is drawn in, for its keys and the mouse.
pub(crate) fn role_prompt_area(screen: Rect, w: &FirstRun) -> Rect {
    text_box::text_area(frame(screen, w))
}

/// Draws the box; a click on it outside the text focuses it. Returns the cursor's cell.
pub(super) fn draw(buf: &mut Buffer, screen: Rect, w: &FirstRun, p: &Palette) -> Option<Position> {
    let whole = frame(screen, w);
    let part = Part {
        cells: whole.intersection(place(screen, w, step_rows(screen, w))),
        above: 0,
        rows: whole.height,
    };
    let mut keys = tabs_to(w, ROLE_PROMPT);
    if w.suggest.open {
        // The first `esc` closes the folder popup, so `tab` moves on instead of taking a folder.
        keys.insert(0, Action::Esc);
    }
    hits::record(part.cells, keys);
    let shown = TextBox {
        title: "Role prompt",
        editor: &w.squad.prompt,
        focused: w.focus == ROLE_PROMPT,
    };
    text_box::draw(buf, part, &shown, p)
}

/// The rows the box takes on `screen`, for what is drawn under it.
pub(super) fn height(screen: Rect, w: &FirstRun) -> u16 {
    frame(screen, w).height
}
