//! The mouse on the main screen (P2-D25): the wheel goes to the pane under the pointer,
//! without moving focus or changing mode; a left press does what a key does. A click on
//! the live terminal also goes to the agent, when the button comes up, and so does a drag
//! there when its CLI takes drags.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use duohive_core::cli_kind::CliKind;
use duohive_core::command::Command;
use duohive_core::event::AgentView;
use duohive_core::names::AgentName;
use duohive_core::org::NodeKey;
use duohive_core::status::AgentState;
use duohive_core::usage::Feature;
use duohive_core::view::DragStep;
use ratatui::layout::{Position, Rect};

use super::{UiEffect, agent, agent_of, drag, menu, panes, select};
use crate::chat;
use crate::filter::Filter;
use crate::focus::{AgentMode, Pane};
use crate::model::{AgentDrag, ClickIntent, Dialog, UiModel};
use crate::render::{
    PaneAreas, chat_extra_limit, chat_hide_at, chat_hint_at, header_count_at, needs_you_item_at,
    needs_you_wheel, org_hit, org_wheel, pane_areas,
};

/// Lines one wheel tick scrolls DuoHive's own views (the snapshot, the chat history).
pub(crate) const WHEEL_LINES: u16 = 3;

/// What a mouse event does. Nothing outside the screen or on one too small for the panes;
/// in a dialog or the first-run wizard a left press, which does what its key does, and in a
/// text editor the wheel too. A drag the agent's CLI is being sent comes before all that,
/// wherever the pointer is, so the CLI always gets its release.
pub(crate) fn on_mouse(m: &mut UiModel, ev: MouseEvent) -> Vec<UiEffect> {
    let at = Position::new(ev.column, ev.row);
    match ev.kind {
        MouseEventKind::Drag(MouseButton::Left) if m.agent_drag.is_some() => {
            return drag_agent(m, at).into_iter().collect();
        }
        MouseEventKind::Up(MouseButton::Left) if m.agent_drag.is_some() => {
            return release_agent(m, Some(at)).into_iter().collect();
        }
        // The release was lost (the window lost focus, say): the button is down again.
        MouseEventKind::Down(MouseButton::Left) if m.agent_drag.is_some() => {
            let mut out: Vec<UiEffect> = release_agent(m, None).into_iter().collect();
            out.extend(on_event(m, ev, at));
            return out;
        }
        _ => {}
    }
    on_event(m, ev, at)
}

/// [`on_mouse`] with no drag going to the agent.
fn on_event(m: &mut UiModel, ev: MouseEvent, at: Position) -> Vec<UiEffect> {
    if !m.screen.contains(at) {
        return Vec::new();
    }
    if matches!(ev.kind, MouseEventKind::Drag(MouseButton::Left))
        && let Some(click) = m.click.as_mut()
    {
        click.moved = true;
    }
    if m.menu.is_some() {
        m.click = None;
        return on_menu(m, ev, at);
    }
    if m.dialog.is_some() || m.wizard.is_some() {
        m.click = None;
        return on_dialog(m, ev, at);
    }
    let Some(areas) = pane_areas(m) else {
        return Vec::new();
    };
    if matches!(ev.kind, MouseEventKind::Drag(MouseButton::Left))
        && let Some(steps) = start_agent_drag(m, &areas, at)
    {
        return steps.into();
    }
    if matches!(ev.kind, MouseEventKind::Drag(MouseButton::Left))
        && m.selection.is_some()
        && m.drag.is_none()
        && m.edge_drag.is_none()
    {
        select::extend(m, at);
        return Vec::new();
    }
    match ev.kind {
        MouseEventKind::ScrollUp => {
            m.click = None;
            on_wheel(m, &areas, at, true)
        }
        MouseEventKind::ScrollDown => {
            m.click = None;
            on_wheel(m, &areas, at, false)
        }
        MouseEventKind::Down(MouseButton::Left) if !areas.zoomed => {
            m.selection = None;
            m.click = None;
            m.drop_typing_wanted();
            on_press(m, &areas, at)
        }
        // Zoomed, a press does nothing else; text in the agent pane can still be selected.
        MouseEventKind::Down(MouseButton::Left) => {
            m.selection = None;
            m.click = None;
            m.drop_typing_wanted();
            // Only for the CLI: a click on the border has nothing to do on release.
            m.click = click_intent(m, &areas, at).filter(|c| c.on_terminal.is_some());
            select::start(m, &areas, at);
            Vec::new()
        }
        MouseEventKind::Down(MouseButton::Right) if !areas.zoomed && !m.typing() => {
            m.click = None;
            on_right_click(m, &areas, at)
        }
        MouseEventKind::Drag(MouseButton::Left) if !areas.zoomed && !m.typing() => {
            on_drag(m, &areas, at);
            Vec::new()
        }
        MouseEventKind::Up(MouseButton::Left) => {
            m.edge_drag = None;
            let click = m.click.take();
            let dropped = drag::drop_it(m);
            let out = if dropped.is_empty() && m.selection.is_some() {
                select::finish(m)
            } else {
                dropped
            };
            let Some(click) = click.filter(|_| out.is_empty()) else {
                return out;
            };
            let to_agent = click_to_agent(m, &areas, &click, at);
            if !areas.zoomed {
                click_to_type(m, &click);
            }
            to_agent.into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// A press with a menu open: a row runs, anywhere else closes it.
fn on_menu(m: &mut UiModel, ev: MouseEvent, at: Position) -> Vec<UiEffect> {
    let pressed = matches!(
        ev.kind,
        MouseEventKind::Down(MouseButton::Left | MouseButton::Right)
    );
    if !pressed {
        return Vec::new();
    }
    let hit = m.menu.as_ref().and_then(|menu| {
        let r = crate::render::menu::rect(m.screen, menu);
        let inside = r.contains(at) && at.y > r.y && at.y + 1 < r.bottom();
        inside.then(|| usize::from(at.y - r.y - 1))
    });
    match hit {
        Some(row) => menu::choose(m, row),
        None => {
            m.menu = None;
            Vec::new()
        }
    }
}

/// A left press in a dialog or the wizard: the keys the clicked button or row stands for.
fn on_dialog(m: &mut UiModel, ev: MouseEvent, at: Position) -> Vec<UiEffect> {
    // The wheel moves the resume picker's highlight, as `↑↓` do.
    if matches!(m.dialog, Some(Dialog::Resume(_))) {
        let wheel = match ev.kind {
            MouseEventKind::ScrollUp => Some(super::Action::Up),
            MouseEventKind::ScrollDown => Some(super::Action::Down),
            _ => None,
        };
        if let Some(a) = wheel {
            return super::update(m, a);
        }
    }
    if on_text(m, ev.kind, at) {
        return Vec::new();
    }
    if ev.kind != MouseEventKind::Down(MouseButton::Left) {
        return Vec::new();
    }
    let Some(keys) = crate::render::keys_at(m, at) else {
        return Vec::new();
    };
    keys.into_iter().flat_map(|k| super::update(m, k)).collect()
}

/// The mouse in a prompt or Give work's task: a press in the text moves the cursor,
/// and the wheel scrolls it wherever the pointer is. `false` leaves the event to the dialog.
fn on_text(m: &mut UiModel, kind: MouseEventKind, at: Position) -> bool {
    let lines = usize::from(WHEEL_LINES);
    let wheel = match kind {
        MouseEventKind::ScrollUp => Some(true),
        MouseEventKind::ScrollDown => Some(false),
        MouseEventKind::Down(MouseButton::Left) => None,
        _ => return false,
    };
    if let Some(Dialog::GiveWork(g)) = &mut m.dialog {
        g.screen = m.screen;
        return match wheel {
            Some(up) => {
                g.wheel(up, lines);
                true
            }
            None => g.click(at),
        };
    }
    if let Some(Dialog::Form(f)) = &mut m.dialog {
        f.screen = m.screen;
        return match wheel {
            Some(up) => {
                f.prompt_wheel(up, lines);
                true
            }
            None => f.prompt_click(at),
        };
    }
    let Some(w) = m.wizard.as_mut().filter(|_| m.dialog.is_none()) else {
        return false;
    };
    w.screen = m.screen;
    match wheel {
        Some(up) => {
            w.role_prompt_wheel(up, lines);
            true
        }
        None => w.role_prompt_click(at),
    }
}

/// A left press on the main screen: a header count sets the filter, the chat's top edge
/// starts a resize, a row selects and starts a drag.
fn on_press(m: &mut UiModel, areas: &PaneAreas, at: Position) -> Vec<UiEffect> {
    if let Some(f) = header_count_at(m, at.x, at.y) {
        crate::filter::set(m, if m.filter == f { Filter::Off } else { f });
        return Vec::new();
    }
    if chat_hint_at(m, at) || chat_hide_at(m, at) {
        return panes::toggle_chat(m);
    }
    if areas.chat.height > 0 && areas.chat.contains(at) && at.y == areas.chat.y {
        m.edge_drag = Some((at.y, m.chat_rows_extra));
    }
    let key = areas
        .org
        .contains(at)
        .then(|| org_hit(m, at))
        .flatten()
        .map(|h| h.key);
    let click = click_intent(m, areas, at);
    let out = on_click(m, areas, at);
    m.click = click;
    if let Some(key) = key {
        drag::start(m, key);
    } else if m.edge_drag.is_none() {
        select::start(m, areas, at);
    }
    out
}

/// The click a press inside the agent pane may become, on the selected agent, read before
/// the press moves anything. A press on an org or Needs you row targets nothing: it selects
/// and keeps that pane's focus, so `↑↓` keep working (OCS-D1).
fn click_intent(m: &UiModel, areas: &PaneAreas, at: Position) -> Option<ClickIntent> {
    if !areas.agent.contains(at) {
        return None;
    }
    let agent = agent_of(m, &m.selected)?;
    // Before its first frame the pane shows DuoHive's own text there.
    let on_terminal = m.live_agent.as_ref() == Some(&agent) && areas.live.contains(at);
    Some(ClickIntent {
        agent,
        moved: false,
        on_terminal: on_terminal.then_some((areas.live, at)),
    })
}

/// The click for the agent's CLI: pressed and released on one cell of its live terminal.
/// Not if the terminal moved or changed size in between (the press can shrink the chat):
/// the cell would no longer be the one that was clicked.
fn click_to_agent(
    m: &UiModel,
    areas: &PaneAreas,
    click: &ClickIntent,
    at: Position,
) -> Option<UiEffect> {
    let same_cell = click.on_terminal == Some((areas.live, at));
    if click.moved || !same_cell || agent_of(m, &m.selected).as_ref() != Some(&click.agent) {
        return None;
    }
    let (col, row) = inner_cell(areas.live, at);
    Some(UiEffect::Click {
        agent: click.agent.clone(),
        col,
        row,
    })
}

/// The pointer reached another cell with the button down, after a press on the live terminal
/// of a CLI that takes drags: the drag is the CLI's from here on, and it gets the press and
/// this movement. `None` leaves the drag to DuoHive's own selection: also when the terminal
/// moved or changed size since the press (as in [`click_to_agent`]), and when the drag could
/// answer the CLI's own question ([`drag_is_safe`]).
fn start_agent_drag(m: &mut UiModel, areas: &PaneAreas, at: Position) -> Option<[UiEffect; 2]> {
    let reach = m.drag_reach?;
    let click = m.click.as_ref()?;
    let (live, pressed) = click.on_terminal?;
    let (col, row) = inner_cell(live, pressed);
    let shown = m.live_agent.as_ref() == Some(&click.agent);
    if at == pressed || live != areas.live || !shown || col.max(row) > reach {
        return None;
    }
    if !drag_is_safe(m.view(&click.agent)) {
        return None;
    }
    let agent = click.agent.clone();
    m.click = None;
    m.selection = None;
    m.agent_drag = Some(AgentDrag {
        agent: agent.clone(),
        last: clamp_to(live, at),
    });
    Some([
        drag_step(agent.clone(), DragStep::Press, live, pressed),
        drag_step(agent, DragStep::Move, live, at),
    ])
}

/// Whether a drag can only select text in the agent's CLI. OpenCode runs a command it asks
/// about when a drag starts beside a button's label, and DuoHive can't always tell that it is
/// asking, so it never gets one; nor does a CLI that is not known. Claude Code ignored every
/// such drag, and while it waits for you DuoHive still selects, so nothing rests on that.
fn drag_is_safe(view: &AgentView) -> bool {
    view.cli == Some(CliKind::Claude) && view.status.state != AgentState::Waiting
}

/// The pointer moved during a drag the CLI is being sent: one step per cell entered.
fn drag_agent(m: &mut UiModel, at: Position) -> Option<UiEffect> {
    let live = agent_drag_area(m)?;
    let drag = m.agent_drag.as_mut()?;
    let cell = clamp_to(live, at);
    if cell == drag.last {
        return None;
    }
    drag.last = cell;
    Some(drag_step(drag.agent.clone(), DragStep::Move, live, cell))
}

/// The button came up at `at`, or unseen, which counts as on the last cell sent.
fn release_agent(m: &mut UiModel, at: Option<Position>) -> Option<UiEffect> {
    let live = agent_drag_area(m);
    let drag = m.agent_drag.take()?;
    let at = at.unwrap_or(drag.last);
    Some(drag_step(drag.agent, DragStep::Release, live?, at))
}

/// Where the terminal being dragged on is drawn; the drag is forgotten when another agent
/// is shown, since the view released it as the stream closed.
fn agent_drag_area(m: &mut UiModel) -> Option<Rect> {
    let agent = &m.agent_drag.as_ref()?.agent;
    let shown = m.live_agent.as_ref() == Some(agent) && m.selected_agent() == Some(agent);
    let area = pane_areas(m).filter(|_| shown).map(|a| a.live);
    if area.is_none() {
        m.agent_drag = None;
    }
    area
}

fn drag_step(agent: AgentName, step: DragStep, live: Rect, at: Position) -> UiEffect {
    let (col, row) = inner_cell(live, at);
    UiEffect::Drag {
        agent,
        step,
        col,
        row,
    }
}

/// The button came up on a click inside the agent pane that never moved: a running agent
/// that is still the selection gets the pane's focus and Typing (CT-D2, CT-D3, OCS-D1). A stopped or errored
/// one keeps the focus the press gave it.
fn click_to_type(m: &mut UiModel, click: &ClickIntent) {
    let still_selected = agent_of(m, &m.selected).as_ref() == Some(&click.agent);
    // A click inside the pane while Typing keeps Typing and asks for nothing.
    let blocked = click.moved || m.dialog.is_some() || m.menu.is_some() || m.typing();
    if blocked || !still_selected || !m.view(&click.agent).status.state.is_running() {
        return;
    }
    m.focus.pane = Pane::Agent;
    agent::request_typing(m, true);
}

/// A right press on a row: select it and open its menu at the pointer.
fn on_right_click(m: &mut UiModel, areas: &PaneAreas, at: Position) -> Vec<UiEffect> {
    if !areas.org.contains(at) {
        return Vec::new();
    }
    let Some(key) = org_hit(m, at).map(|h| h.key) else {
        return Vec::new();
    };
    let out = select(m, key.clone());
    m.menu = Some(menu::build(m, key, at));
    m.outbox.push(Command::Count(Feature::ScreenNodeMenu));
    out
}

/// The pointer moves with the left button held: resize the chat or carry a node.
fn on_drag(m: &mut UiModel, areas: &PaneAreas, at: Position) {
    if let Some((from, extra)) = m.edge_drag {
        let moved = i16::try_from(from).unwrap_or(0) - i16::try_from(at.y).unwrap_or(0);
        let limit = chat_extra_limit(m).max(0);
        m.chat_rows_extra = (extra + moved).clamp(0, limit);
        return;
    }
    if m.drag.is_some() {
        let over = areas
            .org
            .contains(at)
            .then(|| org_hit(m, at))
            .flatten()
            .map(|h| h.key);
        drag::hover(m, over);
    }
}

/// A left press: focus the pane under it (`tab`), and act on the row under it. Leaving
/// the agent pane leaves Typing (`ctrl+q`); a press inside keeps it. The scrolled view
/// stays. The row is read before focus moves: the chat grows while it has focus, so the
/// layout after the move isn't the one that was clicked.
fn on_click(m: &mut UiModel, areas: &PaneAreas, at: Position) -> Vec<UiEffect> {
    if areas.agent.contains(at) {
        m.focus.pane = Pane::Agent;
        return agent::view_if_finished(m);
    }
    let (pane, key, item) = if areas.org.contains(at) {
        let hit = org_hit(m, at);
        // A click on a group's `▾` `▸` folds or unfolds it, then selects it like any click.
        if let Some(h) = hit.as_ref().filter(|h| h.on_mark) {
            panes::toggle_fold(m, &h.key);
        }
        (Pane::Org, hit.map(|h| h.key), None)
    } else if areas.needs_you.contains(at) {
        (Pane::NeedsYou, None, needs_you_item_at(m, at.y))
    } else if areas.chat.contains(at) {
        return on_chat(m);
    } else {
        return Vec::new();
    };
    m.focus.agent_mode = AgentMode::Selected;
    m.focus.pane = pane;
    if let Some(key) = key {
        return select(m, key);
    }
    let Some(i) = item else {
        return Vec::new();
    };
    m.focus.needs_you_cursor = i;
    let effects = panes::needs_you_enter(m)
        .map(|agent| UiEffect::Send(Command::ViewAgent { agent }))
        .into_iter()
        .collect();
    // Revealing the agent moves focus to its pane (`enter`); a click only selects (OCS-D3).
    m.focus.pane = pane;
    m.focus.agent_mode = AgentMode::Selected;
    effects
}

/// A press in the chat focuses the input.
fn on_chat(m: &mut UiModel) -> Vec<UiEffect> {
    m.focus.agent_mode = AgentMode::Selected;
    m.focus.pane = Pane::Chat;
    Vec::new()
}

/// Selects `key`, as `↑↓` onto it would (a finished agent is marked seen); a team or
/// role isn't folded.
fn select(m: &mut UiModel, key: NodeKey) -> Vec<UiEffect> {
    if key == m.selected {
        return Vec::new();
    }
    m.selected = key;
    match agent_of(m, &m.selected) {
        Some(a) if m.view(&a).status.state == AgentState::Finished => {
            vec![UiEffect::Send(Command::ViewAgent { agent: a })]
        }
        _ => Vec::new(),
    }
}

fn on_wheel(m: &mut UiModel, areas: &PaneAreas, at: Position, up: bool) -> Vec<UiEffect> {
    if areas.agent.contains(at) {
        let (col, row) = inner_cell(areas.live, at);
        return vec![UiEffect::Wheel { up, col, row }];
    }
    if !areas.zoomed && areas.chat.contains(at) {
        chat::scroll(m, up, usize::from(WHEEL_LINES));
    } else if !areas.zoomed && areas.org.contains(at) {
        org_wheel(m, up, usize::from(WHEEL_LINES));
    } else if !areas.zoomed && areas.needs_you.contains(at) {
        needs_you_wheel(m, up);
    }
    Vec::new()
}

/// `at` as a 1-based cell of `live`; a pointer on the border or padding takes the
/// nearest cell inside.
fn inner_cell(live: Rect, at: Position) -> (u16, u16) {
    let at = clamp_to(live, at);
    (at.x - live.x + 1, at.y - live.y + 1)
}

/// The cell of `live` nearest to `at`.
fn clamp_to(live: Rect, at: Position) -> Position {
    let clamp = |v: u16, start: u16, len: u16| v.clamp(start, start + len.max(1) - 1);
    Position::new(
        clamp(at.x, live.x, live.width),
        clamp(at.y, live.y, live.height),
    )
}
