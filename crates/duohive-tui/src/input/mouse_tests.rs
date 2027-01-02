//! The mouse on the main screen (P2-D25, P4-D2): where the wheel goes, what it never does,
//! and the chat history's scrolling.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use duohive_core::cli_kind::CliKind;
use duohive_core::command::Command;
use duohive_core::org::NodeKey;
use duohive_core::status::AgentState;
use duohive_core::testkit::n;
use duohive_core::time::Millis;
use duohive_core::view::{DragStep, X10_MAX};
use ratatui::layout::Rect;

use super::mouse::{WHEEL_LINES, on_mouse};
use super::{Action, UiEffect};
use crate::chat::{chat_action, chat_key};
use crate::fixtures::{ctx, mins, render_lines, spec_model, status, view};
use crate::focus::{AgentMode, Pane};
use crate::model::UiModel;
use crate::render::{PaneAreas, chat_history_fit, pane_areas};

const W: u16 = 120;
const H: u16 = 36;

pub(super) fn model() -> UiModel {
    let mut m = spec_model();
    m.screen = Rect::new(0, 0, W, H);
    m
}

pub(super) fn areas(m: &UiModel) -> PaneAreas {
    pane_areas(m).unwrap()
}

pub(super) fn mouse(kind: MouseEventKind, x: u16, y: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    }
}

pub(super) fn wheel(up: bool, x: u16, y: u16) -> MouseEvent {
    let kind = if up {
        MouseEventKind::ScrollUp
    } else {
        MouseEventKind::ScrollDown
    };
    mouse(kind, x, y)
}

pub(super) fn middle(r: Rect) -> (u16, u16) {
    (r.x + r.width / 2, r.y + r.height / 2)
}

#[test]
fn wheel_over_agent_pane_asks_live_for_a_tick_at_the_inner_cell() {
    let mut m = model();
    let live = areas(&m).live;
    let effects = on_mouse(&mut m, wheel(true, live.x + 4, live.y + 2));
    assert_eq!(
        effects,
        [UiEffect::Wheel {
            up: true,
            col: 5,
            row: 3
        }]
    );
}

#[test]
fn wheel_cell_is_inner_pane_relative_and_border_clamped() {
    let mut m = model();
    let a = areas(&m);
    // The pane's left border, on the live area's second row.
    let effects = on_mouse(&mut m, wheel(false, a.agent.x, a.live.y + 1));
    assert_eq!(
        effects,
        [UiEffect::Wheel {
            up: false,
            col: 1,
            row: 2
        }]
    );
    // The bottom-right border corner takes the last inner cell.
    let effects = on_mouse(
        &mut m,
        wheel(false, a.agent.right() - 1, a.agent.bottom() - 1),
    );
    assert_eq!(
        effects,
        [UiEffect::Wheel {
            up: false,
            col: a.live.width,
            row: a.live.height
        }]
    );
}

#[test]
fn horizontal_wheel_ignored() {
    let mut m = model();
    let (x, y) = middle(areas(&m).live);
    for kind in [MouseEventKind::ScrollLeft, MouseEventKind::ScrollRight] {
        assert_eq!(on_mouse(&mut m, mouse(kind, x, y)), []);
    }
}

#[test]
fn wheel_does_not_move_focus() {
    let mut m = model();
    m.focus.pane = Pane::Org;
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, wheel(true, x, y));
    assert_eq!(m.focus.pane, Pane::Org);
    m.focus.pane = Pane::Agent;
    m.focus.agent_mode = AgentMode::Typing;
    let (x, y) = middle(areas(&m).chat);
    on_mouse(&mut m, wheel(true, x, y));
    assert_eq!(m.focus.pane, Pane::Agent);
    assert_eq!(m.focus.agent_mode, AgentMode::Typing);
}

#[test]
fn wheel_scrolls_org_and_needs_you_without_moving_selection() {
    let mut m = model();
    m.screen = Rect::new(0, 0, 100, 24);
    // Enough Needs you items that the list overflows its rows.
    for i in 0..6 {
        let mut item = m.needs_you[0].clone();
        item.agent = n(&format!("squad-{}", i % 3 + 1));
        m.needs_you.push(item);
    }
    let selected = m.selected.clone();
    let pane = m.focus.pane;
    let a = areas(&m);
    let (x, y) = middle(a.org);
    assert_eq!(on_mouse(&mut m, wheel(false, x, y)), []);
    let Some((top, key)) = m.org_scroll.clone() else {
        panic!("the wheel left no offset");
    };
    assert!(top > 0, "scrolled down");
    assert_eq!(key, selected, "the offset belongs to the selection");
    assert_eq!(on_mouse(&mut m, wheel(true, x, y)), []);
    assert_eq!(m.org_scroll.as_ref().map(|s| s.0), Some(0));
    let (x, y) = middle(a.needs_you);
    assert_eq!(on_mouse(&mut m, wheel(false, x, y)), []);
    assert_eq!(m.needs_scroll, 1);
    assert_eq!(on_mouse(&mut m, wheel(true, x, y)), []);
    assert_eq!(m.needs_scroll, 0);
    assert_eq!((m.selected.clone(), m.focus.pane), (selected, pane));
}

#[test]
fn wheel_ignored_in_dialogs_confirmations_settings_worktrees() {
    let base = model();
    let (x, y) = middle(areas(&base).live);
    let click = mouse(
        MouseEventKind::Down(crossterm::event::MouseButton::Left),
        x,
        y,
    );
    let opened: [fn(&mut UiModel); 4] = [
        |m| drop(super::settings::open(m)),
        |m| drop(super::worktrees::open(m)),
        |m| drop(super::give_work::open(m)),
        |m| m.dialog = Some(super::confirm("Stop?", Vec::new(), "Stop", stop_duo(m))),
    ];
    for open in opened {
        let mut m = base.clone();
        open(&mut m);
        assert!(m.dialog.is_some());
        let before = m.clone();
        assert_eq!(on_mouse(&mut m, wheel(true, x, y)), []);
        assert_eq!(on_mouse(&mut m, click), []);
        assert_eq!(m, before);
    }
}

#[test]
fn mouse_ignored_on_too_small_screen() {
    let mut small = model();
    small.screen = Rect::new(0, 0, 40, 10);
    let before = small.clone();
    for ev in [
        wheel(true, 5, 5),
        wheel(false, 5, 5),
        press(5, 5),
        mouse(MouseEventKind::Down(MouseButton::Right), 5, 5),
    ] {
        assert_eq!(on_mouse(&mut small, ev), []);
    }
    assert_eq!(small, before);
}

#[test]
fn mouse_outside_screen_ignored() {
    let mut m = model();
    let before = m.clone();
    for (x, y) in [(W, 5), (5, H), (W + 10, H + 10)] {
        for kind in [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::ScrollUp,
            MouseEventKind::Drag(MouseButton::Left),
        ] {
            assert_eq!(on_mouse(&mut m, mouse(kind, x, y)), []);
        }
    }
    assert_eq!(m, before);
}

fn stop_duo(m: &UiModel) -> duohive_core::command::Command {
    duohive_core::command::Command::StopAgent {
        agent: m.org.duo.name.clone(),
    }
}

/// A model whose chat holds `count` one-row lines `m01x`, `m02x`, …, Duo at rest.
fn chatty(count: usize) -> UiModel {
    let mut m = model();
    let duo = m.org.duo.name.clone();
    m.agents
        .insert(duo, view(status(AgentState::Idle, mins(1))));
    let you = duohive_core::chat::ChatKind::You { message: None };
    m.chat.entries = (1..=count)
        .map(|i| {
            let id = u64::try_from(i).unwrap();
            crate::fixtures::chat_entry(id, Millis(0), you.clone(), &format!("m{i:02}x"))
        })
        .collect();
    m
}

fn shown(m: &UiModel) -> String {
    render_lines(m, &ctx(), W, H).join("\n")
}

#[test]
fn wheel_scrolls_chat_history() {
    let mut m = chatty(40);
    let (len, room) = chat_history_fit(&m).unwrap();
    assert_eq!(len, 40);
    let (x, y) = middle(areas(&m).chat);
    assert_eq!(on_mouse(&mut m, wheel(true, x, y)), []);
    let lines = usize::from(WHEEL_LINES);
    assert_eq!(m.chat.scroll, Some(len - room - lines));
    let text = shown(&m);
    assert!(text.contains("m37x"), "{text}");
    assert!(!text.contains("m38x"), "{text}");
}

#[test]
fn chat_scrolled_title() {
    let mut m = chatty(40);
    let (x, y) = middle(areas(&m).chat);
    on_mouse(&mut m, wheel(true, x, y));
    let duo = m.org.duo.name.to_string();
    let text = shown(&m);
    let title = text
        .lines()
        .find(|l| l.contains(&format!("⬢ {duo} · ◦ idle")))
        .unwrap_or_default();
    assert!(title.contains("· scrolled"), "{title}");
}

#[test]
fn chat_scrolled_stays_put_on_new_line() {
    let mut m = chatty(40);
    let (x, y) = middle(areas(&m).chat);
    on_mouse(&mut m, wheel(true, x, y));
    m.apply(duohive_core::event::Event::ChatLine(
        crate::fixtures::chat_entry(41, Millis(0), duohive_core::chat::ChatKind::Duo, "m41x"),
    ));
    let text = shown(&m);
    assert!(text.contains("m37x") && !text.contains("m38x"), "{text}");
}

#[test]
fn chat_wheel_past_bottom_follows_newest() {
    let mut m = chatty(40);
    let (x, y) = middle(areas(&m).chat);
    on_mouse(&mut m, wheel(true, x, y));
    on_mouse(&mut m, wheel(false, x, y));
    assert_eq!(m.chat.scroll, None);
    assert!(shown(&m).contains("m40x"));
}

#[test]
fn chat_send_returns_to_newest() {
    let mut m = chatty(40);
    let (x, y) = middle(areas(&m).chat);
    on_mouse(&mut m, wheel(true, x, y));
    m.focus.pane = Pane::Chat;
    chat_action(&mut m, Action::Char('h'));
    let effects = chat_action(&mut m, Action::Enter);
    assert!(
        matches!(effects.as_slice(), [UiEffect::Send(_)]),
        "{effects:?}"
    );
    assert_eq!(m.chat.scroll, None);
}

#[test]
fn chat_pgup_pgdn_page_with_focus() {
    let mut m = chatty(40);
    m.focus.pane = Pane::Chat;
    let (len, room) = chat_history_fit(&m).unwrap();
    let page = room - 1;
    let pgup = chat_key(KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE)).unwrap();
    let pgdn = chat_key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE)).unwrap();
    chat_action(&mut m, pgup);
    assert_eq!(m.chat.scroll, Some(len - room - page));
    chat_action(&mut m, pgdn);
    assert_eq!(m.chat.scroll, None);
}

pub(super) fn press(x: u16, y: u16) -> MouseEvent {
    mouse(MouseEventKind::Down(MouseButton::Left), x, y)
}

/// The screen cell where `text` is drawn inside `r`, found on the rendered frame.
pub(super) fn cell_of(m: &UiModel, r: Rect, text: &str) -> (u16, u16) {
    let lines = render_lines(m, &ctx(), W, H);
    for y in r.y..r.bottom() {
        let line: String = lines[usize::from(y)]
            .chars()
            .skip(usize::from(r.x))
            .take(usize::from(r.width))
            .collect();
        if let Some(i) = line.find(text) {
            let x = u16::try_from(line[..i].chars().count()).unwrap();
            return (r.x + x, y);
        }
    }
    panic!("{text} not drawn in {r:?}");
}

fn no_pane_input(effects: &[UiEffect]) -> bool {
    effects.iter().all(|e| {
        !matches!(
            e,
            UiEffect::Pane(_) | UiEffect::Wheel { .. } | UiEffect::Click { .. }
        )
    })
}

#[test]
fn click_pane_focuses() {
    for pane in [Pane::Org, Pane::NeedsYou, Pane::Agent, Pane::Chat] {
        let mut m = model();
        m.focus.pane = if pane == Pane::Org {
            Pane::Chat
        } else {
            Pane::Org
        };
        let a = areas(&m);
        let r = match pane {
            Pane::Org => a.org,
            Pane::NeedsYou => a.needs_you,
            Pane::Agent => a.agent,
            Pane::Chat => a.chat,
        };
        // A cell with no row: Needs you's title row, else the bottom-right inner corner.
        let at = if pane == Pane::NeedsYou {
            press(r.x + 2, r.y)
        } else {
            press(r.right() - 2, r.bottom() - 2)
        };
        on_mouse(&mut m, at);
        assert_eq!(m.focus.pane, pane, "{pane:?}");
    }
}

#[test]
fn click_agent_selects_and_shows_terminal() {
    let mut m = model();
    let (x, y) = cell_of(&m, areas(&m).org, "billing-api");
    let effects = on_mouse(&mut m, press(x, y));
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
    assert_eq!(m.focus.pane, Pane::Org);
    assert!(no_pane_input(&effects));
    // A finished agent is marked seen, as `↓` onto it does.
    let (x, y) = cell_of(&m, areas(&m).org, "squad-2");
    let effects = on_mouse(&mut m, press(x, y));
    assert_eq!(
        effects,
        [UiEffect::Send(Command::ViewAgent {
            agent: n("squad-2")
        })]
    );
}

#[test]
fn click_duo_selects() {
    let mut m = model();
    let (x, y) = cell_of(&m, areas(&m).org, "⬢ Duo");
    on_mouse(&mut m, press(x, y));
    assert_eq!(m.selected, NodeKey::Duo);
}

#[test]
fn click_team_and_role_select_without_folding() {
    let mut m = model();
    let (x, y) = cell_of(&m, areas(&m).org, "Payments");
    on_mouse(&mut m, press(x, y));
    assert!(matches!(m.selected, NodeKey::Team(_)), "{:?}", m.selected);
    assert!(m.folded.is_empty());
    let (x, y) = cell_of(&m, areas(&m).org, "Backend");
    on_mouse(&mut m, press(x, y));
    assert!(matches!(m.selected, NodeKey::Role(_)), "{:?}", m.selected);
    assert!(m.folded.is_empty());
}

#[test]
fn a_click_on_the_fold_mark_folds_and_selects() {
    let mut m = model();
    let (x, y) = cell_of(&m, areas(&m).org, "▾ Payments");
    on_mouse(&mut m, press(x, y));
    assert!(matches!(m.selected, NodeKey::Team(_)), "{:?}", m.selected);
    assert!(m.folded.contains(&m.selected));
    // The mark now reads `▸`; a click on it unfolds.
    let (x, y) = cell_of(&m, areas(&m).org, "▸ Payments");
    on_mouse(&mut m, press(x, y));
    assert!(m.folded.is_empty());
    // The second cell of the label (the space) is not the mark's glyph but still on it.
    let (x, y) = cell_of(&m, areas(&m).org, "▾ Backend");
    on_mouse(&mut m, press(x + 1, y));
    assert_eq!(m.folded.len(), 1);
}

#[test]
fn a_click_elsewhere_on_a_group_only_selects() {
    let mut m = model();
    let (x, y) = cell_of(&m, areas(&m).org, "▾ Payments");
    // On the name, and on the rule after it.
    for dx in [3, 14] {
        on_mouse(&mut m, press(x + dx, y));
        assert!(matches!(m.selected, NodeKey::Team(_)), "{:?}", m.selected);
        assert!(m.folded.is_empty(), "dx {dx}");
    }
}

#[test]
fn a_click_on_a_problem_line_selects_its_agent() {
    let mut m = model();
    m.agents.get_mut(&n("billing-api")).unwrap().problem = Some("not found".to_owned());
    let (x, y) = cell_of(&m, areas(&m).org, "✕ not found");
    on_mouse(&mut m, press(x, y));
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
    assert!(m.folded.is_empty());
}

#[test]
fn click_needs_you_row_selects_and_views_the_agent() {
    let mut m = model();
    let a = areas(&m);
    let (x, y) = cell_of(&m, a.needs_you, "billing-api");
    let effects = on_mouse(&mut m, press(x, y));
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
    assert_eq!(m.focus.pane, Pane::NeedsYou);
    assert_eq!(m.focus.agent_mode, AgentMode::Selected);
    assert_eq!(
        effects,
        [UiEffect::Send(Command::ViewAgent {
            agent: n("billing-api")
        })]
    );
}

#[test]
fn click_agent_pane_starts_typing_on_release() {
    let mut m = model();
    m.focus.pane = Pane::Org;
    m.live_agent = Some(n("auth-service"));
    let (x, y) = middle(areas(&m).live);
    let effects = on_mouse(&mut m, press(x, y));
    assert_eq!(m.focus.pane, Pane::Agent);
    assert_eq!(m.focus.agent_mode, AgentMode::Selected, "not on press");
    assert!(no_pane_input(&effects));
    on_mouse(&mut m, release(x, y));
    assert!(m.typing());
}

fn typing() -> UiModel {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    m.focus.pane = Pane::Agent;
    m.focus.agent_mode = AgentMode::Typing;
    m
}

#[test]
fn click_inside_while_typing_keeps_typing() {
    let mut m = typing();
    let (x, y) = middle(areas(&m).live);
    let effects = on_mouse(&mut m, press(x, y));
    assert_eq!(m.focus.agent_mode, AgentMode::Typing);
    assert!(no_pane_input(&effects));
}

#[test]
fn click_outside_while_typing_leaves_typing() {
    let mut m = typing();
    let (x, y) = cell_of(&m, areas(&m).org, "billing-api");
    on_mouse(&mut m, press(x, y));
    assert_eq!(m.focus.agent_mode, AgentMode::Selected);
    assert_eq!(m.focus.pane, Pane::Org);
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
}

#[test]
fn a_click_in_the_terminal_goes_to_the_agent_on_release() {
    // Not typing yet, typing, and zoomed: the CLI gets the cell under the pointer.
    for (mut m, zoomed) in [(model(), false), (typing(), false), (typing(), true)] {
        m.live_agent = Some(n("auth-service"));
        m.zoomed = zoomed;
        let live = areas(&m).live;
        let at = (live.x + 4, live.y + 2);
        assert!(no_pane_input(&on_mouse(&mut m, press(at.0, at.1))));
        let want = UiEffect::Click {
            agent: n("auth-service"),
            col: 5,
            row: 3,
        };
        assert_eq!(on_mouse(&mut m, release(at.0, at.1)), [want]);
        assert!(m.typing(), "zoomed: {zoomed}");
    }
}

#[test]
fn a_click_outside_the_terminal_never_reaches_the_agent() {
    let a = areas(&typing());
    let border = (a.agent.x, a.agent.y + 3);
    for at in [border, middle(a.org), middle(a.needs_you), middle(a.chat)] {
        assert!(no_pane_input(&click(&mut typing(), at)), "{at:?}");
    }
}

#[test]
fn a_drag_in_the_terminal_never_reaches_the_agent() {
    for zoomed in [false, true] {
        let mut m = typing();
        m.zoomed = zoomed;
        let live = areas(&m).live;
        let (x, y) = (live.x + 2, live.y + 1);
        on_mouse(&mut m, press(x, y));
        on_mouse(&mut m, drag_to(x + 7, y));
        assert_eq!(
            on_mouse(&mut m, release(x + 7, y)),
            [UiEffect::CopySelection]
        );
        // Out and back again is still a drag.
        on_mouse(&mut m, press(x, y));
        on_mouse(&mut m, drag_to(x + 7, y));
        on_mouse(&mut m, drag_to(x, y));
        assert_eq!(on_mouse(&mut m, release(x, y)), []);
    }
}

#[test]
fn a_click_that_resized_the_terminal_is_not_sent() {
    let mut m = typing();
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, press(x, y));
    m.chat_rows_extra += 2;
    assert_eq!(on_mouse(&mut m, release(x, y)), []);
}

#[test]
fn click_keeps_scrolled_view() {
    let mut m = model();
    m.scrolled = true;
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, press(x, y));
    assert!(m.scrolled);
    let (x, y) = middle(areas(&m).chat);
    on_mouse(&mut m, press(x, y));
    assert!(m.scrolled);
}

#[test]
fn click_other_agent_shows_it_live() {
    let mut m = model();
    m.scrolled = true;
    let (x, y) = cell_of(&m, areas(&m).org, "billing-api");
    on_mouse(&mut m, press(x, y));
    // The selection moved: the app loop drops the old stream and its snapshot, and
    // opens billing-api's (live_tests: stream_closes_on_selection_change).
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
}

#[test]
fn click_ignored_while_zoomed() {
    let mut m = model();
    m.focus.pane = Pane::Agent;
    m.zoomed = true;
    let before = m.clone();
    let a = areas(&m);
    for (x, y) in [middle(a.live), (0, 3), (W - 1, H - 2)] {
        assert_eq!(on_mouse(&mut m, press(x, y)), []);
    }
    assert_eq!(m, before);
}

#[test]
fn middle_click_ignored() {
    let mut m = model();
    m.focus.pane = Pane::Chat;
    let before = m.clone();
    let (x, y) = cell_of(&m, areas(&m).org, "billing-api");
    assert_eq!(
        on_mouse(
            &mut m,
            mouse(MouseEventKind::Down(MouseButton::Middle), x, y)
        ),
        []
    );
    assert_eq!(m, before);
}

#[test]
fn click_release_ignored() {
    let mut m = model();
    m.focus.pane = Pane::Chat;
    let before = m.clone();
    let (x, y) = cell_of(&m, areas(&m).org, "billing-api");
    assert_eq!(
        on_mouse(&mut m, mouse(MouseEventKind::Up(MouseButton::Left), x, y)),
        []
    );
    assert_eq!(m, before);
}

#[test]
fn click_with_chat_focused_hits_the_row_drawn() {
    // The chat grows while it has focus; the click is on the layout drawn then.
    let mut m = model();
    m.focus.pane = Pane::Chat;
    let a = areas(&m);
    let (x, y) = cell_of(&m, a.needs_you, "billing-api");
    let effects = on_mouse(&mut m, press(x, y));
    assert_eq!(m.focus.pane, Pane::NeedsYou);
    assert_eq!(
        effects,
        [UiEffect::Send(Command::ViewAgent {
            agent: n("billing-api")
        })]
    );
    let mut m = model();
    m.focus.pane = Pane::Chat;
    let (x, y) = cell_of(&m, areas(&m).org, "squad-1");
    on_mouse(&mut m, press(x, y));
    assert_eq!(m.selected, NodeKey::Agent(n("squad-1")));
}

/// P2-D25's scrolling over `ChatEntry` history, with friction entry 13: following the
/// newest, a reply taller than the history shows its start, and scrolling counts from
/// what is shown.
#[test]
fn chat_scroll_kept_from_p2_d25() {
    let mut m = chatty(40);
    let (_, room) = chat_history_fit(&m).unwrap();
    let tall: Vec<String> = (1..=room + 4).map(|i| format!("r{i:02}y")).collect();
    m.apply(duohive_core::event::Event::ChatLine(
        crate::fixtures::chat_entry(
            41,
            Millis(0),
            duohive_core::chat::ChatKind::Duo,
            &tall.join("\n"),
        ),
    ));
    let (len, _) = chat_history_fit(&m).unwrap();
    assert_eq!(len, 40 + room + 4);
    let text = shown(&m);
    assert!(
        text.contains("r01y") && !text.contains(&tall[room]),
        "{text}"
    );
    let (x, y) = middle(areas(&m).chat);
    on_mouse(&mut m, wheel(true, x, y));
    assert_eq!(m.chat.scroll, Some(40 - usize::from(WHEEL_LINES)));
    on_mouse(&mut m, wheel(false, x, y));
    assert_eq!(m.chat.scroll, None);
}

fn release(x: u16, y: u16) -> MouseEvent {
    mouse(MouseEventKind::Up(MouseButton::Left), x, y)
}

fn drag_to(x: u16, y: u16) -> MouseEvent {
    mouse(MouseEventKind::Drag(MouseButton::Left), x, y)
}

/// A full click (press, release) at `at`; the release's effects.
fn click(m: &mut UiModel, at: (u16, u16)) -> Vec<UiEffect> {
    on_mouse(m, press(at.0, at.1));
    on_mouse(m, release(at.0, at.1))
}

fn org_cell(m: &UiModel, text: &str) -> (u16, u16) {
    cell_of(m, areas(m).org, text)
}

#[test]
fn press_alone_does_not_start_typing() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    let (x, y) = org_cell(&m, "billing-api");
    on_mouse(&mut m, press(x, y));
    assert_eq!(m.focus.agent_mode, AgentMode::Selected);
    assert!(!m.typing());
}

#[test]
fn click_org_row_of_a_running_agent_selects_and_keeps_org_focus() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    let at = org_cell(&m, "billing-api");
    click(&mut m, at);
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
    assert_eq!(m.focus.pane, Pane::Org);
    assert!(!m.typing(), "the arrow keys must still move the tree");
    assert_eq!(m.typing_wanted, None);
}

#[test]
fn click_org_row_before_the_stream_opens_requests_nothing() {
    let mut m = model();
    m.live_agent = None;
    let at = org_cell(&m, "billing-api");
    click(&mut m, at);
    assert_eq!(m.focus.pane, Pane::Org);
    assert_eq!(m.typing_wanted, None);
    assert_eq!(m.footer_note, None);
}

#[test]
fn click_org_row_of_a_stopped_or_errored_agent_stays_selected() {
    let mut m = model();
    let at = org_cell(&m, "pay-qa");
    m.live_agent = Some(n("pay-qa"));
    click(&mut m, at);
    assert_eq!(
        m.focus.pane,
        Pane::Org,
        "a stopped agent's row only selects"
    );
    assert_eq!(m.focus.agent_mode, AgentMode::Selected);
    assert_eq!(m.typing_wanted, None);
    m.agents.get_mut(&n("billing-api")).unwrap().status = status(AgentState::Errored, mins(1));
    let at = org_cell(&m, "billing-api");
    click(&mut m, at);
    assert_eq!(m.focus.agent_mode, AgentMode::Selected);
    assert_eq!(m.typing_wanted, None);
}

#[test]
fn click_finished_agent_marks_it_seen_and_does_not_type() {
    let mut m = model();
    m.live_agent = Some(n("squad-2"));
    let at = org_cell(&m, "squad-2");
    let pressed = on_mouse(&mut m, press(at.0, at.1));
    assert_eq!(
        pressed,
        [UiEffect::Send(Command::ViewAgent {
            agent: n("squad-2")
        })]
    );
    on_mouse(&mut m, release(at.0, at.1));
    assert!(!m.typing());
    assert_eq!(m.focus.pane, Pane::Org);
}

#[test]
fn click_needs_you_agent_row_selects_and_keeps_needs_you_focus() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    let at = cell_of(&m, areas(&m).needs_you, "billing-api");
    click(&mut m, at);
    assert!(!m.typing());
    assert_eq!(m.focus.pane, Pane::NeedsYou);
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
}

#[test]
fn click_team_and_role_keep_focus_on_org() {
    let mut m = model();
    for text in ["Payments", "Backend"] {
        let at = org_cell(&m, text);
        click(&mut m, at);
        assert_eq!(m.focus.pane, Pane::Org, "{text}");
        assert_eq!(m.typing_wanted, None);
    }
}

#[test]
fn drag_from_an_org_row_does_not_start_typing() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    let (x, y) = org_cell(&m, "billing-api");
    let (tx, ty) = org_cell(&m, "squad-1");
    on_mouse(&mut m, press(x, y));
    on_mouse(&mut m, drag_to(tx, ty));
    on_mouse(&mut m, release(tx, ty));
    assert!(!m.typing());
    assert_eq!(m.typing_wanted, None);
}

#[test]
fn drag_in_the_agent_pane_selects_text_and_does_not_start_typing() {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    let live = areas(&m).live;
    on_mouse(&mut m, press(live.x + 2, live.y + 1));
    on_mouse(&mut m, drag_to(live.x + 9, live.y + 1));
    on_mouse(&mut m, release(live.x + 9, live.y + 1));
    assert!(!m.typing());
}

#[test]
fn chat_edge_resize_does_not_start_typing() {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    let chat = areas(&m).chat;
    on_mouse(&mut m, press(chat.x + 4, chat.y));
    on_mouse(&mut m, drag_to(chat.x + 4, chat.y.saturating_sub(2)));
    on_mouse(&mut m, release(chat.x + 4, chat.y.saturating_sub(2)));
    assert!(!m.typing());
}

#[test]
fn release_without_a_press_does_not_start_typing() {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, release(x, y));
    assert!(!m.typing());
    assert_eq!(m.typing_wanted, None);
}

#[test]
fn an_agent_stopped_between_press_and_release_does_not_get_typing() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    m.selected = NodeKey::Agent(n("billing-api"));
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, press(x, y));
    m.agents.get_mut(&n("billing-api")).unwrap().status = status(AgentState::Stopped, mins(1));
    on_mouse(&mut m, release(x, y));
    assert!(!m.typing());
    assert_eq!(m.typing_wanted, None);
}

#[test]
fn a_selection_moved_by_a_key_between_press_and_release_does_not_get_typing() {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    m.selected = NodeKey::Agent(n("billing-api"));
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, press(x, y));
    m.selected = NodeKey::Agent(n("auth-service"));
    on_mouse(&mut m, release(x, y));
    assert!(!m.typing());
}

#[test]
fn a_key_between_press_and_release_clears_the_click() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    m.selected = NodeKey::Agent(n("billing-api"));
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, press(x, y));
    assert!(m.click.is_some());
    super::update(&mut m, Action::Esc);
    assert!(m.click.is_none());
    on_mouse(&mut m, release(x, y));
    assert!(!m.typing());
}

#[test]
fn clicks_while_zoomed_start_nothing_new() {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    m.zoomed = true;
    m.focus.pane = Pane::Agent;
    let (x, y) = middle(m.screen);
    click(&mut m, (x, y));
    assert_eq!(m.focus.agent_mode, AgentMode::Selected);
    assert!(m.click.is_none());
}

#[test]
fn clicking_another_row_while_typing_leaves_typing_and_selects() {
    let mut m = typing();
    m.live_agent = Some(n("auth-service"));
    let at = org_cell(&m, "billing-api");
    click(&mut m, at);
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
    assert_eq!(m.focus.pane, Pane::Org);
    assert!(!m.typing());
    assert_eq!(m.typing_wanted, None);
    let before = m.selected.clone();
    let effects = super::update(&mut m, Action::Down);
    assert_ne!(m.selected, before, "↓ moves the selection");
    assert!(
        effects.iter().all(|e| !matches!(e, UiEffect::Pane(_))),
        "no key reaches an agent: {effects:?}"
    );
}

#[test]
fn right_click_never_starts_typing() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    let (x, y) = org_cell(&m, "billing-api");
    on_mouse(
        &mut m,
        mouse(MouseEventKind::Down(MouseButton::Right), x, y),
    );
    on_mouse(&mut m, mouse(MouseEventKind::Up(MouseButton::Right), x, y));
    assert!(!m.typing());
}

#[test]
fn a_click_that_starts_typing_keeps_the_scrolled_snapshot() {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    m.scrolled = true;
    let (x, y) = middle(areas(&m).live);
    click(&mut m, (x, y));
    assert!(m.typing());
    assert!(m.scrolled);
}

#[test]
fn a_click_inside_while_typing_never_leaves_a_pending_request_that_eats_keys() {
    let mut m = typing();
    // The live terminal is momentarily not published (a stream re-open).
    m.live_agent = None;
    let (x, y) = middle(areas(&m).live);
    click(&mut m, (x, y));
    assert_eq!(m.focus.agent_mode, AgentMode::Typing);
    assert_eq!(m.typing_wanted, None);
    let effects = super::update(
        &mut m,
        Action::Type(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE)),
    );
    assert!(
        effects.iter().any(|e| matches!(e, UiEffect::Pane(_))),
        "a typed key still reaches the agent: {effects:?}"
    );
}

#[test]
fn a_new_press_cancels_a_pending_request_so_a_text_drag_never_starts_typing() {
    let mut m = model();
    m.live_agent = None;
    m.selected = NodeKey::Agent(n("billing-api"));
    let live = areas(&m).live;
    click(&mut m, (live.x + 2, live.y + 1));
    assert_eq!(m.typing_wanted, Some(n("billing-api")));
    // The user presses in the pane to select text; the terminal goes live mid-drag.
    on_mouse(&mut m, press(live.x + 2, live.y + 1));
    assert_eq!(m.typing_wanted, None);
    m.live_agent = Some(n("billing-api"));
    m.start_wanted_typing();
    on_mouse(&mut m, drag_to(live.x + 9, live.y + 1));
    on_mouse(&mut m, release(live.x + 9, live.y + 1));
    assert!(!m.typing());
}

#[test]
fn an_unmapped_key_between_press_and_release_cancels_the_click_as_the_app_loop_dispatches_it() {
    let mut m = model();
    m.live_agent = Some(n("billing-api"));
    m.selected = NodeKey::Agent(n("billing-api"));
    let (x, y) = middle(areas(&m).live);
    on_mouse(&mut m, press(x, y));
    assert!(m.click.is_some());
    // 'x' is bound to nothing in the org pane, so `map_key` answers None.
    let key = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
    assert_eq!(super::map_key(&m, key), None);
    assert_eq!(super::handle_key(&mut m, key), []);
    assert!(m.click.is_none());
    on_mouse(&mut m, release(x, y));
    assert!(!m.typing());
}

/// auth-service selected, its live terminal shown by a CLI that takes drags (SGR).
fn takes_drags() -> UiModel {
    let mut m = model();
    m.live_agent = Some(n("auth-service"));
    m.drag_reach = Some(u16::MAX);
    m
}

/// A drag step for auth-service at a cell of its terminal, from 1.
fn to_cli(step: DragStep, col: u16, row: u16) -> UiEffect {
    UiEffect::Drag {
        agent: n("auth-service"),
        step,
        col,
        row,
    }
}

/// Presses on the live terminal's cell (3, 2) and drags to (6, 4).
fn start_drag(m: &mut UiModel) -> Rect {
    let live = areas(m).live;
    assert_eq!(on_mouse(m, press(live.x + 2, live.y + 1)), []);
    assert_eq!(
        on_mouse(m, drag_to(live.x + 5, live.y + 3)),
        [to_cli(DragStep::Press, 3, 2), to_cli(DragStep::Move, 6, 4)]
    );
    live
}

#[test]
fn a_drag_goes_to_an_agent_that_takes_it() {
    for (is_typing, zoomed) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut m = takes_drags();
        m.zoomed = zoomed;
        if is_typing || zoomed {
            m.focus.pane = Pane::Agent;
        }
        if is_typing {
            m.focus.agent_mode = AgentMode::Typing;
        }
        let live = start_drag(&mut m);
        assert_eq!(m.selection, None, "nothing is drawn reversed");
        assert_eq!(
            on_mouse(&mut m, drag_to(live.x + 7, live.y + 3)),
            [to_cli(DragStep::Move, 8, 4)]
        );
        assert_eq!(
            on_mouse(&mut m, release(live.x + 7, live.y + 3)),
            [to_cli(DragStep::Release, 8, 4)]
        );
        assert_eq!(m.agent_drag, None);
        assert_eq!(m.typing(), is_typing, "a drag never starts Typing");
        assert_eq!(m.typing_wanted, None);
    }
}

#[test]
fn moves_within_a_cell_are_sent_once() {
    let mut m = takes_drags();
    let live = start_drag(&mut m);
    assert_eq!(on_mouse(&mut m, drag_to(live.x + 5, live.y + 3)), []);
    // Beyond the edge, every position is the same nearest cell.
    let edge = on_mouse(&mut m, drag_to(live.x + 5, live.bottom()));
    assert_eq!(edge, [to_cli(DragStep::Move, 6, live.height)]);
    assert_eq!(on_mouse(&mut m, drag_to(live.x + 5, live.bottom() + 1)), []);
}

#[test]
fn a_movement_within_the_pressed_cell_does_not_start_a_drag() {
    let mut m = takes_drags();
    let live = areas(&m).live;
    on_mouse(&mut m, press(live.x + 2, live.y + 1));
    assert_eq!(on_mouse(&mut m, drag_to(live.x + 2, live.y + 1)), []);
    assert_eq!(m.agent_drag, None);
}

#[test]
fn a_drag_outside_the_terminal_is_clamped() {
    let live = areas(&takes_drags()).live;
    let (w, h) = (live.width, live.height);
    let cases = [
        ((live.x + 5, 0), (6, 1)),
        ((live.x + 5, live.bottom() + 2), (6, h)),
        ((0, live.y + 3), (1, 4)),
        ((live.right(), live.y + 3), (w, 4)),
        // Outside the window altogether.
        ((W + 20, H + 20), (w, h)),
    ];
    for (at, (col, row)) in cases {
        let mut m = takes_drags();
        start_drag(&mut m);
        on_mouse(&mut m, drag_to(live.x + 20, live.y + 5));
        assert_eq!(
            on_mouse(&mut m, drag_to(at.0, at.1)),
            [to_cli(DragStep::Move, col, row)],
            "{at:?}"
        );
        assert_eq!(
            on_mouse(&mut m, release(at.0, at.1)),
            [to_cli(DragStep::Release, col, row)],
            "{at:?}"
        );
    }
}

#[test]
fn a_release_is_sent_after_a_key_or_a_dialog() {
    let mut m = takes_drags();
    let live = start_drag(&mut m);
    super::handle_key(
        &mut m,
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE),
    );
    super::update(&mut m, Action::Esc);
    super::update(&mut m, Action::Settings);
    assert!(m.dialog.is_some());
    assert_eq!(
        on_mouse(&mut m, drag_to(live.x + 6, live.y + 3)),
        [to_cli(DragStep::Move, 7, 4)]
    );
    assert_eq!(
        on_mouse(&mut m, release(live.x + 6, live.y + 3)),
        [to_cli(DragStep::Release, 7, 4)]
    );
    assert!(m.dialog.is_some(), "the release does nothing else");
}

#[test]
fn leaving_the_agent_mid_drag_ends_it() {
    let mut m = takes_drags();
    let live = start_drag(&mut m);
    m.selected = NodeKey::Agent(n("billing-api"));
    m.live_agent = Some(n("billing-api"));
    for ev in [
        drag_to(live.x + 9, live.y + 5),
        drag_to(live.x + 11, live.y + 5),
        release(live.x + 11, live.y + 5),
    ] {
        assert_eq!(on_mouse(&mut m, ev), []);
    }
    assert_eq!(m.agent_drag, None);
    assert!(!m.typing());
}

#[test]
fn a_new_press_ends_a_drag_whose_release_was_lost() {
    let mut m = takes_drags();
    start_drag(&mut m);
    let at = org_cell(&m, "billing-api");
    assert_eq!(
        on_mouse(&mut m, press(at.0, at.1)),
        [to_cli(DragStep::Release, 6, 4)]
    );
    assert_eq!(m.agent_drag, None);
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
}

#[test]
fn a_press_x10_cannot_name_stays_local() {
    for (col, goes) in [(X10_MAX, true), (X10_MAX + 1, false)] {
        let mut m = takes_drags();
        m.screen = Rect::new(0, 0, 400, 40);
        m.drag_reach = Some(X10_MAX);
        let live = areas(&m).live;
        assert!(live.width > X10_MAX + 10);
        let (x, y) = (live.x + col - 1, live.y + 1);
        on_mouse(&mut m, press(x, y));
        let moved = on_mouse(&mut m, drag_to(x + 5, y));
        let let_go = on_mouse(&mut m, release(x + 5, y));
        if goes {
            assert_eq!(moved.first(), Some(&to_cli(DragStep::Press, col, 2)));
            assert_eq!(let_go, [to_cli(DragStep::Release, col + 5, 2)]);
        } else {
            assert_eq!(moved, []);
            assert_eq!(let_go, [UiEffect::CopySelection]);
        }
    }
}

#[test]
fn the_wheel_mid_drag_goes_to_the_agent() {
    let mut m = takes_drags();
    let live = start_drag(&mut m);
    assert_eq!(
        on_mouse(&mut m, wheel(true, live.x + 5, live.y + 3)),
        [UiEffect::Wheel {
            up: true,
            col: 6,
            row: 4
        }]
    );
    assert_eq!(
        on_mouse(&mut m, drag_to(live.x + 6, live.y + 3)),
        [to_cli(DragStep::Move, 7, 4)],
        "the drag goes on"
    );
}

#[test]
fn a_press_that_resized_the_terminal_selects_locally() {
    let mut m = takes_drags();
    let live = areas(&m).live;
    on_mouse(&mut m, press(live.x + 2, live.y + 1));
    m.chat_rows_extra += 2;
    assert_ne!(areas(&m).live, live);
    assert_eq!(on_mouse(&mut m, drag_to(live.x + 5, live.y + 2)), []);
    assert_eq!(
        on_mouse(&mut m, release(live.x + 5, live.y + 2)),
        [UiEffect::CopySelection]
    );
}

#[test]
fn duohive_still_selects_in_the_chat_and_needs_you() {
    let a = areas(&takes_drags());
    for pane in [a.chat, a.needs_you] {
        let mut m = takes_drags();
        let (x, y) = (pane.x + 3, pane.y + 1);
        on_mouse(&mut m, press(x, y));
        assert_eq!(on_mouse(&mut m, drag_to(x + 5, y)), []);
        assert_eq!(
            on_mouse(&mut m, release(x + 5, y)),
            [UiEffect::CopySelection]
        );
    }
}

/// Presses, drags and releases over auth-service's terminal: DuoHive must select the text.
fn assert_selects(mut m: UiModel, what: &str) {
    let live = areas(&m).live;
    let (x, y) = (live.x + 2, live.y + 1);
    // A press on a finished agent also marks it as seen.
    on_mouse(&mut m, press(x, y));
    assert_eq!(on_mouse(&mut m, drag_to(x + 3, y)), [], "{what}");
    assert_eq!(
        on_mouse(&mut m, release(x + 3, y)),
        [UiEffect::CopySelection],
        "{what}"
    );
}

/// `takes_drags` with auth-service in `state`, its session launched on `cli`.
fn running(cli: Option<CliKind>, state: AgentState) -> UiModel {
    let mut m = takes_drags();
    let v = m.agents.get_mut(&n("auth-service")).unwrap();
    v.cli = cli;
    v.status.state = state;
    m
}

const RUNNING: [AgentState; 5] = [
    AgentState::Starting,
    AgentState::Working,
    AgentState::Waiting,
    AgentState::Finished,
    AgentState::Idle,
];

#[test]
fn a_drag_over_opencode_always_selects_locally() {
    for state in RUNNING {
        // The org says Claude Code: what counts is the CLI that is running.
        for cli in [Some(CliKind::Opencode), None] {
            assert_selects(running(cli, state), &format!("{cli:?} {state:?}"));
        }
    }
}

#[test]
fn a_drag_over_a_waiting_claude_code_selects_locally() {
    let m = running(Some(CliKind::Claude), AgentState::Waiting);
    assert_selects(m, "waiting");
}

#[test]
fn a_drag_goes_to_claude_code_unless_it_waits() {
    for state in RUNNING {
        if state == AgentState::Waiting {
            continue;
        }
        let mut m = running(Some(CliKind::Claude), state);
        let live = areas(&m).live;
        on_mouse(&mut m, press(live.x + 2, live.y + 1));
        assert_eq!(
            on_mouse(&mut m, drag_to(live.x + 5, live.y + 3)),
            [to_cli(DragStep::Press, 3, 2), to_cli(DragStep::Move, 6, 4)],
            "{state:?}"
        );
    }
}

#[test]
fn an_agent_that_starts_waiting_mid_drag_still_gets_its_release() {
    let mut m = takes_drags();
    let live = start_drag(&mut m);
    let v = m.agents.get_mut(&n("auth-service")).unwrap();
    v.status.state = AgentState::Waiting;
    assert_eq!(
        on_mouse(&mut m, drag_to(live.x + 6, live.y + 3)),
        [to_cli(DragStep::Move, 7, 4)]
    );
    let up = release(live.x + 6, live.y + 3);
    assert_eq!(on_mouse(&mut m, up), [to_cli(DragStep::Release, 7, 4)]);
    assert_eq!(on_mouse(&mut m, up), [], "exactly one release");
}
