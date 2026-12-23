//! The Give work dialog over the main screen (UI §4.5).

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::button_row::{self, Button};
use super::fg;
use super::form::{FOCUS, Line, TEXT_X, centred, panel};
use super::text_box::{self, BORDER_ROWS, Part, TextBox};
use crate::format::{format_age, width, wrap_words};
use crate::forms::{GiveFocus, GiveWork, Variant};
use crate::input::Action;
use crate::theme::Palette;
use duohive_core::time::Millis;
use duohive_core::worktree::{RunIn, TaskId};

/// As wide as an agent's form (UI §4.4.1).
const WIDTH: u16 = 80;
/// `Run   `: the label column.
const LABEL: u16 = 6;
/// A role's label column: `Goes to  ` (UI §4.5).
const ROLE_LABEL: u16 = 9;
const GOES_TO: &str = "Goes to";
/// In `Goes to`, and outside it.
const PICK_HINT: &str = "↑↓ pick another";
const PICK_TAB_HINT: &str = "tab to pick another";
const NO_FREE: &str = "No free agent · ctrl+s proposes one";
const CARD_HOLDS: &str = "(the approval card holds the task)";
/// Cells after the muted text at a row's end, and after the buttons.
const RIGHT_GAP: u16 = 3;
const BUTTONS_GAP: u16 = 2;

/// Where the dialog goes on a screen, and what is under its task box.
struct Layout {
    frame: Rect,
    /// The task's box, border included.
    task: Rect,
    body: Vec<Body>,
}

/// The dialog's place on `screen`: the task's box is as tall as its text, up to what the rows
/// under it leave of the screen (UI §4.5).
fn layout(screen: Rect, g: &GiveWork, now: Millis) -> Layout {
    let box_width = centred(screen, WIDTH, 0)
        .width
        .saturating_sub(2 * (1 + TEXT_X));
    let body = body_rows(g, usize::from(box_width), now);
    // The rows under the box: a note, the body and the buttons.
    let under = body.len() + usize::from(g.note.is_some()) + 1;
    let room = usize::from(screen.height).saturating_sub(2 + BORDER_ROWS + under);
    let rows = text_box::rows_for(&g.task, text_box::text_cells(box_width), room) + BORDER_ROWS;
    let frame = centred(screen, WIDTH, rows + under);
    let task = Rect {
        x: frame.x + 1 + TEXT_X,
        y: frame.y + 1,
        width: box_width,
        height: u16::try_from(rows).unwrap_or(u16::MAX),
    };
    Layout { frame, task, body }
}

/// The cells the task is drawn in, for its keys and the mouse.
pub(crate) fn task_area(screen: Rect, g: &GiveWork) -> Rect {
    text_box::text_area(layout(screen, g, g.since).task)
}

/// Draws the dialog centred over `area`; returns where the terminal cursor goes.
pub(super) fn draw(
    buf: &mut Buffer,
    area: Rect,
    g: &GiveWork,
    now: Millis,
    p: &Palette,
) -> Option<Position> {
    let Layout { frame, task, body } = layout(area, g, now);
    if task.width == 0 {
        return None;
    }
    panel(buf, frame, &g.title(), p);
    let x0 = frame.x + 1;
    let right = frame.right().saturating_sub(1);
    let last = frame.bottom().saturating_sub(2);
    let part = Part {
        cells: task.intersection(Rect {
            height: frame.height.saturating_sub(1),
            ..frame
        }),
        above: 0,
        rows: task.height,
    };
    if !g.asking {
        super::hits::record(part.cells, tabs(g, GiveFocus::Task, None));
    }
    let shown = TextBox {
        title: "Task",
        editor: &g.task,
        focused: g.focus == GiveFocus::Task,
    };
    let cursor = text_box::draw(buf, part, &shown, p);
    let mut lines = (task.bottom()..last).map(|y| Line { x0, y, right });
    if let Some(note) = &g.note
        && let Some(line) = lines.next()
    {
        line.put(x0 + TEXT_X, note, fg(p.attention), buf);
    }
    for (row, line) in body.iter().zip(lines) {
        draw_body(buf, row, line, g, p);
    }
    let line = Line { x0, y: last, right };
    if g.asking {
        let at = Position::new(x0 + TEXT_X, last);
        text_box::draw_question(buf, at, usize::from(right.saturating_sub(at.x)), p);
        return None;
    }
    draw_buttons(buf, line, g, p);
    cursor.filter(|at| area.contains(*at))
}

/// The keys that move focus to `to`, then press `then`.
fn tabs(g: &GiveWork, to: GiveFocus, then: Option<Action>) -> Vec<Action> {
    let mut keys = vec![Action::Tab; g.tabs_to(to)];
    keys.extend(then);
    keys
}

/// The hint, the button that gives the work, and Cancel.
fn draw_buttons(buf: &mut Buffer, line: Line, g: &GiveWork, p: &Palette) {
    let give = Button {
        label: g.give_label().to_owned(),
        focused: g.focus == GiveFocus::Give,
        enabled: g.can_give(),
        keys: vec![Action::Save],
    };
    let cancel = Button {
        label: "[ Cancel ]".to_owned(),
        focused: g.focus == GiveFocus::Cancel,
        enabled: true,
        keys: vec![Action::Esc],
    };
    let hint = (g.hint(), p.fg_muted);
    button_row::draw(buf, line, BUTTONS_GAP, (&hint.0, hint.1), [give, cancel], p);
}

/// The label column: `Run   `, or a role's wider `Goes to  ` (UI §4.5's mocks).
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
}

/// The lines under the task box for the dialog's variant; `cells` is the room for them.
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
            wrap_words(&line, cells)
                .into_iter()
                .map(Body::Plain)
                .collect()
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

/// The Run radios, and why `new worktree` can't be chosen.
fn run_choice(g: &GiveWork) -> Vec<Body> {
    let mut out = vec![Body::Run];
    if let Some(why) = &g.worktree_blocked {
        out.push(Body::Muted(why.clone()));
    }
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
    wrap_words(&line, cells.saturating_sub(usize::from(label_cells(g))))
        .into_iter()
        .enumerate()
        .map(|(i, l)| Body::Labelled((i == 0).then_some("Run"), l))
        .collect()
}

fn draw_body(buf: &mut Buffer, row: &Body, line: Line, g: &GiveWork, p: &Palette) {
    let x0 = line.x0 + TEXT_X;
    let label = x0 + label_cells(g);
    match row {
        Body::Plain(t) => {
            line.put(x0, t, fg(p.fg), buf);
        }
        Body::Muted(t) => {
            line.put(label, t, fg(p.fg_muted), buf);
        }
        Body::Labelled(name, t) => {
            line.put(x0, name.unwrap_or_default(), fg(p.fg), buf);
            line.put(label, t, fg(p.fg), buf);
        }
        Body::GoesTo(t) => {
            line.put(x0, GOES_TO, fg(p.fg), buf);
            let hint = if g.focus == GiveFocus::Pick {
                line.put(label - 1, FOCUS, fg(p.border_focus), buf);
                PICK_HINT
            } else {
                PICK_TAB_HINT
            };
            let x = line.put(label, t, fg(p.fg), buf);
            put_right(buf, line, x, hint, p);
            click(line, x0, line.right, tabs(g, GiveFocus::Pick, None), g);
        }
        Body::Run => draw_run(buf, line, g, p),
    }
}

/// Muted text at the end of a row, clear of what ends at `x`.
fn put_right(buf: &mut Buffer, line: Line, x: u16, text: &str, p: &Palette) {
    let at = line.right.saturating_sub(RIGHT_GAP + cells(text));
    line.put(at.max(x + RIGHT_GAP), text, fg(p.fg_muted), buf);
}

/// A click on the cells `from..to` of `line` presses `keys`, unless the question is open.
fn click(line: Line, from: u16, to: u16, keys: Vec<Action>, g: &GiveWork) {
    if g.asking {
        return;
    }
    let area = Rect {
        x: from,
        y: line.y,
        width: to.saturating_sub(from),
        height: 1,
    };
    super::hits::record(area, keys);
}

/// `Run   ( ) new worktree   (•) ~/code/pay-qa        agent default: directory`; a click on a
/// choice picks it.
fn draw_run(buf: &mut Buffer, line: Line, g: &GiveWork, p: &Palette) {
    let x0 = line.x0 + TEXT_X;
    let from = x0 + label_cells(g);
    line.put(x0, "Run", fg(p.fg), buf);
    if g.focus == GiveFocus::Run {
        line.put(from - 1, FOCUS, fg(p.border_focus), buf);
    }
    let radio = |on: bool| if on { "(•)" } else { "( )" };
    let wt_style = if g.worktree_blocked.is_some() {
        fg(p.fg_muted)
    } else {
        fg(p.fg)
    };
    let wt = format!("{} new worktree", radio(g.run == RunIn::NewWorktree));
    let x = line.put(from, &wt, wt_style, buf);
    let pick = |a| tabs(g, GiveFocus::Run, Some(a));
    click(line, from, x, pick(Action::Left), g);
    let dir = g.dir.as_deref().unwrap_or("no directory set");
    let in_dir = format!("{} {dir}", radio(g.run == RunIn::Directory));
    let from = x + RIGHT_GAP;
    let x = line.put(from, &in_dir, fg(p.fg), buf);
    click(line, from, x, pick(Action::Right), g);
    let default = if g.default_worktree {
        "agent default: worktree"
    } else {
        "agent default: directory"
    };
    put_right(buf, line, x, default, p);
}
