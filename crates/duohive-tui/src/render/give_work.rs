//! The Give work dialog over the main screen (UI §4.5).

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;

use super::form::{centred, panel};
use super::prompt_editor::{draw_question, draw_text};
use super::{fg, put};
use crate::format::{format_age, width, wrap_words};
use crate::forms::{GiveFocus, GiveWork, Variant};
use crate::theme::Palette;
use duohive_core::time::Millis;
use duohive_core::worktree::{RunIn, TaskId};

/// The mock-ups' width; narrower screens get the screen less a margin.
const WIDTH: u16 = 90;
/// Cells between the border and the text.
const PAD: u16 = 1;
/// `Task  `, `Run   `: the label column.
const LABEL: u16 = 6;
/// A role's label column: `Goes to  ` (UI §4.5).
const ROLE_LABEL: u16 = 9;
/// `[ ` and ` ]` around the task.
const BRACKETS: u16 = 4;
const GOES_TO: &str = "Goes to";
/// In `Goes to`, and outside it.
const PICK_HINT: &str = "↑↓ pick another";
const PICK_TAB_HINT: &str = "tab to pick another";
/// Cells from where either starts to the border, as in the role mock-up.
const PICK_RIGHT: u16 = 32;
const NO_FREE: &str = "No free agent · enter proposes one";
const CARD_HOLDS: &str = "(the approval card holds the task)";
const GIVE_DISABLED: &str = "[ Give work ] (disabled)";
const SEND_AS_MESSAGE: &str = "[ Send as message instead ]";
const GAP: &str = "   ";
const FOCUS: &str = "▌";
/// Cells after the hint, as in the mock-ups.
const HINT_RIGHT: u16 = 6;

/// Where the dialog goes on a screen, and what is under its task box.
struct Layout {
    frame: Rect,
    /// The task's cells.
    text: Rect,
    body: Vec<Body>,
}

/// The dialog's place on `screen`: the task box is as tall as its text, up to what the rows
/// under it leave of the screen (UI §4.5).
fn layout(screen: Rect, g: &GiveWork, now: Millis) -> Layout {
    let label = label_cells(g);
    let inside = WIDTH
        .min(screen.width.saturating_sub(4))
        .saturating_sub(2 * (1 + PAD) + label);
    let cells = inside.saturating_sub(BRACKETS);
    let body = body_rows(g, usize::from(inside), now);
    let under = body.len() + usize::from(g.note.is_some()) + usize::from(has_hint_row(g));
    let room = usize::from(screen.height).saturating_sub(2 + under);
    let rows = g.task.total_rows(usize::from(cells)).min(room).max(1);
    let frame = centred(screen, WIDTH, rows + under);
    let text = Rect {
        x: frame.x + 1 + PAD + label + BRACKETS / 2,
        y: frame.y + 1,
        width: cells,
        height: u16::try_from(rows).unwrap_or(u16::MAX),
    };
    Layout { frame, text, body }
}

/// The cells the task is drawn in, for its keys and the mouse.
pub(crate) fn task_area(screen: Rect, g: &GiveWork) -> Rect {
    layout(screen, g, g.since).text
}

/// The busy variant ends on its buttons, as UI §4.5's mock; the footer has its keys. Every
/// variant has room for the question.
fn has_hint_row(g: &GiveWork) -> bool {
    g.asking || g.variant != Variant::Busy
}

/// Draws the dialog and its `hint` centred over `area`; returns where the terminal cursor goes.
pub(super) fn draw(
    buf: &mut Buffer,
    area: Rect,
    (g, hint): (&GiveWork, &str),
    now: Millis,
    p: &Palette,
) -> Option<Position> {
    let Layout { frame, text, body } = layout(area, g, now);
    if text.width == 0 {
        return None;
    }
    panel(buf, frame, &g.title(), p);
    let x0 = frame.x + 1 + PAD;
    let right = frame.right().saturating_sub(1);
    let at = |x: u16, y: u16, s: &str, st: Style, buf: &mut Buffer| {
        put(buf, x, y, s, usize::from(right.saturating_sub(x)), st)
    };
    let task_focus = g.focus == GiveFocus::Task;
    at(x0, text.y, "Task", fg(p.fg), buf);
    if task_focus {
        let mark = x0 + label_cells(g) - 1;
        at(mark, text.y, FOCUS, fg(p.border_focus), buf);
    }
    let fill = "_".repeat(usize::from(text.width));
    for y in text.y..text.bottom() {
        at(text.x - BRACKETS / 2, y, "[ ", fg(p.fg), buf);
        at(text.x, y, &fill, fg(p.fg_muted), buf);
        at(text.right(), y, " ]", fg(p.fg), buf);
    }
    let cursor = draw_text(buf, text, &g.task, p);
    let mut y = text.bottom();
    if let Some(n) = &g.note {
        at(x0, y, n, fg(p.attention), buf);
        y += 1;
    }
    for row in &body {
        draw_body(buf, row, (x0, y, right), g, p);
        y += 1;
    }
    if has_hint_row(g) {
        let hx = right.saturating_sub(HINT_RIGHT + cells(hint)).max(x0);
        let y = frame.bottom().saturating_sub(2);
        if g.asking {
            let room = usize::from(right.saturating_sub(hx));
            draw_question(buf, Position::new(hx, y), room, p);
        } else {
            at(hx, y, hint, fg(p.fg_muted), buf);
        }
    }
    (task_focus && !g.asking && area.contains(cursor)).then_some(cursor)
}

/// The label column: `Task  `, or a role's wider `Goes to  ` (UI §4.5's mocks).
fn label_cells(g: &GiveWork) -> u16 {
    if g.role().is_some() {
        ROLE_LABEL
    } else {
        LABEL
    }
}

fn cells(s: &str) -> u16 {
    u16::try_from(width(s)).unwrap_or(u16::MAX)
}

/// A line under the task box.
enum Body {
    /// The Run choice.
    Run,
    /// Muted text at the label column.
    Muted(String),
    /// Text at the label column, after its label when it has one.
    Labelled(Option<&'static str>, String),
    /// A role's `Goes to`: the picked agent and how long it has been at rest.
    GoesTo(String),
    /// Text from the left edge.
    Plain(String),
    /// The busy variant's buttons.
    Buttons,
}

/// The lines under the task box for the dialog's variant; `cells` is the room after the label.
fn body_rows(g: &GiveWork, cells: usize, now: Millis) -> Vec<Body> {
    match &g.variant {
        Variant::Fresh => run_choice(g),
        Variant::NextTurn { worktree } => next_turn(g, worktree.as_ref(), cells),
        Variant::Busy => {
            let line = format!(
                "{agent} is {}. Give work when it is at rest, or send this as a message: \
                 it is typed in when {agent} is at rest.",
                g.state.word(),
                agent = g.agent,
            );
            let mut out = plain_lines(&line, cells + usize::from(label_cells(g)));
            out.push(Body::Buttons);
            out
        }
        Variant::Pending => vec![Body::Plain(format!(
            "{} is still taking the last task",
            g.agent
        ))],
        Variant::Role { .. } => {
            let at_rest = format_age(now - g.since);
            let mut out = vec![Body::GoesTo(format!(
                "{} ({} {at_rest})",
                g.agent,
                g.state.word()
            ))];
            if g.has_run_choice() {
                out.extend(run_choice(g));
            } else {
                out.extend(next_turn(g, g.pick_worktree(), cells));
            }
            out
        }
        Variant::RoleNoneFree { .. } => vec![
            Body::Labelled(Some(GOES_TO), NO_FREE.to_owned()),
            Body::Labelled(None, CARD_HOLDS.to_owned()),
        ],
    }
}

/// The Run radios, why `new worktree` can't be chosen, and what a fresh session does.
fn run_choice(g: &GiveWork) -> Vec<Body> {
    let mut out = vec![Body::Run];
    if let Some(why) = &g.worktree_blocked {
        out.push(Body::Muted(why.clone()));
    }
    out.push(Body::Plain("Starts a fresh session.".to_owned()));
    out
}

/// `Run   in <where>, as the next turn of <agent>'s session`.
fn next_turn(g: &GiveWork, worktree: Option<&TaskId>, cells: usize) -> Vec<Body> {
    let place = match (worktree, &g.dir) {
        (Some(id), _) => format!("worktree {}", id.0),
        (None, Some(d)) => d.clone(),
        (None, None) => "its directory".to_owned(),
    };
    let line = format!("in {place}, as the next turn of {}'s session", g.agent);
    wrap_words(&line, cells)
        .into_iter()
        .enumerate()
        .map(|(i, l)| Body::Labelled((i == 0).then_some("Run"), l))
        .collect()
}

fn plain_lines(text: &str, cells: usize) -> Vec<Body> {
    wrap_words(text, cells)
        .into_iter()
        .map(Body::Plain)
        .collect()
}

fn draw_body(buf: &mut Buffer, row: &Body, pos: (u16, u16, u16), g: &GiveWork, p: &Palette) {
    let (x0, y, right) = pos;
    let label = label_cells(g);
    let at = |x: u16, s: &str, st: Style, buf: &mut Buffer| {
        put(buf, x, y, s, usize::from(right.saturating_sub(x)), st)
    };
    match row {
        Body::Plain(t) => {
            at(x0, t, fg(p.fg), buf);
        }
        Body::Muted(t) => {
            at(x0 + label, t, fg(p.fg_muted), buf);
        }
        Body::Labelled(name, t) => {
            if let Some(name) = name {
                at(x0, name, fg(p.fg), buf);
            }
            at(x0 + label, t, fg(p.fg), buf);
        }
        Body::GoesTo(t) => {
            at(x0, GOES_TO, fg(p.fg), buf);
            let (mark, hint) = if g.focus == GiveFocus::Pick {
                (FOCUS, PICK_HINT)
            } else {
                (" ", PICK_TAB_HINT)
            };
            let x = at(x0 + label, mark, fg(p.border_focus), buf);
            let x = at(x, t, fg(p.fg), buf);
            let hx = right.saturating_sub(PICK_RIGHT);
            at(hx.max(x + 3), hint, fg(p.fg_muted), buf);
        }
        Body::Run => draw_run(buf, (x0, y, right), g, p),
        Body::Buttons => draw_buttons(buf, (x0, y, right), g, p),
    }
}

/// `[ Give work ] (disabled)   ▌[ Send as message instead ]`, centred.
fn draw_buttons(buf: &mut Buffer, pos: (u16, u16, u16), g: &GiveWork, p: &Palette) {
    let (x0, y, right) = pos;
    let at = |x: u16, s: &str, st: Style, buf: &mut Buffer| {
        put(buf, x, y, s, usize::from(right.saturating_sub(x)), st)
    };
    let mark = if g.focus == GiveFocus::SendAsMessage {
        FOCUS
    } else {
        " "
    };
    let all = cells(GIVE_DISABLED) + cells(GAP) + cells(mark) + cells(SEND_AS_MESSAGE);
    let room = right.saturating_sub(x0);
    let mut x = x0 + room.saturating_sub(all) / 2;
    x = at(x, GIVE_DISABLED, fg(p.fg_muted), buf);
    x = at(x, GAP, fg(p.fg), buf);
    x = at(x, mark, fg(p.border_focus), buf);
    let send = if g.can_give() { p.fg } else { p.fg_muted };
    at(x, SEND_AS_MESSAGE, fg(send), buf);
}

/// `Run   ( ) new worktree   (•) ~/code/pay-qa        agent default: directory`.
fn draw_run(buf: &mut Buffer, pos: (u16, u16, u16), g: &GiveWork, p: &Palette) {
    let (x0, y, right) = pos;
    let at = |x: u16, s: &str, st: Style, buf: &mut Buffer| {
        put(buf, x, y, s, usize::from(right.saturating_sub(x)), st)
    };
    let run_label = format!("{:<1$}", "Run", usize::from(label_cells(g) - 1));
    let mut x = at(x0, &run_label, fg(p.fg), buf);
    let mark = if g.focus == GiveFocus::Run {
        FOCUS
    } else {
        " "
    };
    x = at(x, mark, fg(p.border_focus), buf);
    let radio = |on: bool| if on { "(•)" } else { "( )" };
    let wt_style = if g.worktree_blocked.is_some() {
        fg(p.fg_muted)
    } else {
        fg(p.fg)
    };
    let wt = format!("{} new worktree", radio(g.run == RunIn::NewWorktree));
    x = at(x, &wt, wt_style, buf);
    let dir = g.dir.as_deref().unwrap_or("no directory set");
    let in_dir = format!("   {} {dir}", radio(g.run == RunIn::Directory));
    x = at(x, &in_dir, fg(p.fg), buf);
    let default = if g.default_worktree {
        "agent default: worktree"
    } else {
        "agent default: directory"
    };
    let aligned = right.saturating_sub(HINT_RIGHT - 2 + cells(default));
    at(aligned.max(x + 3), default, fg(p.fg_muted), buf);
}
