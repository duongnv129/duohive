//! Focus, folding, chat resizing and the chat pane's keys (UI §3, §4.11, P2-D8, P2-D9).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use duohive_core::command::Command;
use duohive_core::event::{Event, Snapshot};
use duohive_core::names::NodeName;
use duohive_core::org::{NodeKey, RoleKey};
use duohive_core::status::AgentState;
use duohive_core::testkit::n;
use ratatui::layout::Rect;

use super::{Action, UiEffect, map_key, update};
use crate::fixtures::{NOW, chat_entry, mins, spec_model, status};
use crate::focus::{Pane, layout};
use crate::model::UiModel;
use crate::tree::tree_rows;
use duohive_core::chat::ChatKind;

fn key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

fn code(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}

fn ctrl(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::CONTROL)
}

fn nn(s: &str) -> NodeName {
    NodeName::parse(s).unwrap()
}

fn qa_role() -> NodeKey {
    NodeKey::Role(RoleKey {
        team: Some(nn("Payments")),
        role: nn("QA"),
    })
}

/// Maps and applies one key, as the app loop does.
fn press(m: &mut UiModel, k: KeyEvent) -> Vec<UiEffect> {
    match map_key(m, k) {
        Some(a) => update(m, a),
        None => Vec::new(),
    }
}

fn type_text(m: &mut UiModel, text: &str) {
    for c in text.chars() {
        assert_eq!(press(m, key(c)), []);
    }
}

fn chat_focused() -> UiModel {
    let mut m = spec_model();
    m.focus.pane = Pane::Chat;
    m
}

fn set_duo(m: &mut UiModel, state: AgentState) {
    m.agents.get_mut(&n("Duo")).unwrap().status = status(state, mins(1));
}

#[test]
fn tab_cycles_org_needs_you_agent_chat() {
    for needs_you in [true, false] {
        let mut m = spec_model();
        if !needs_you {
            m.needs_you.clear();
        }
        let mut seen = vec![m.focus.pane];
        for _ in 0..4 {
            assert_eq!(press(&mut m, code(KeyCode::Tab)), []);
            seen.push(m.focus.pane);
        }
        assert_eq!(
            seen,
            [
                Pane::Org,
                Pane::NeedsYou,
                Pane::Agent,
                Pane::Chat,
                Pane::Org
            ]
        );
    }
}

#[test]
fn shift_tab_reverses() {
    let mut m = spec_model();
    let mut seen = Vec::new();
    for _ in 0..4 {
        press(&mut m, code(KeyCode::BackTab));
        seen.push(m.focus.pane);
    }
    assert_eq!(seen, [Pane::Chat, Pane::Agent, Pane::NeedsYou, Pane::Org]);
}

#[test]
fn ctrl_arrows_resize_chat_within_p2_d3_bounds() {
    let mut m = spec_model();
    m.screen = Rect::new(0, 0, 120, 36);
    assert_eq!(map_key(&m, ctrl(KeyCode::Up)), Some(Action::ChatGrow));
    assert_eq!(map_key(&m, ctrl(KeyCode::Down)), Some(Action::ChatShrink));
    let chat = |m: &UiModel| {
        layout(m.screen, m.chat_rows_extra, false)
            .unwrap()
            .chat
            .height
    };
    press(&mut m, ctrl(KeyCode::Up));
    assert_eq!(chat(&m), 7);
    for _ in 0..40 {
        press(&mut m, ctrl(KeyCode::Up));
    }
    // The agent pane keeps 6 rows: 36 - header - footer - 6.
    assert_eq!(m.chat_rows_extra, 22);
    assert_eq!(chat(&m), 28);
    for _ in 0..40 {
        press(&mut m, ctrl(KeyCode::Down));
    }
    // Never below UI §3's size.
    assert_eq!(m.chat_rows_extra, 0);
    assert_eq!(chat(&m), 6);
    // It works from the chat too, where letters type.
    m.focus.pane = Pane::Chat;
    press(&mut m, ctrl(KeyCode::Up));
    assert_eq!(m.chat_rows_extra, 1);
}

#[test]
fn fold_hides_children_and_shows_count() {
    let mut m = spec_model();
    m.selected = qa_role();
    assert_eq!(press(&mut m, code(KeyCode::Left)), []);
    assert!(m.folded.contains(&qa_role()));
    let rows = tree_rows(&m, true, false, NOW);
    assert!(rows.iter().all(|r| r.label != "pay-qa"));
    let qa = rows.iter().find(|r| r.key == Some(qa_role())).unwrap();
    assert_eq!(qa.label, "▸ QA");
    assert_eq!(qa.right, "(1)");
    // The wide tree hides the children too, and keeps the count.
    let wide = tree_rows(&m, false, true, NOW);
    assert!(wide.iter().all(|r| r.label != "pay-qa"));
    assert!(wide.iter().any(|r| r.label == "▸ QA" && r.right == "(1)"));
    assert_eq!(press(&mut m, code(KeyCode::Right)), []);
    assert!(!m.folded.contains(&qa_role()));
    // `enter` on a group toggles.
    press(&mut m, code(KeyCode::Enter));
    assert!(m.folded.contains(&qa_role()));
    press(&mut m, code(KeyCode::Enter));
    assert!(m.folded.is_empty());
}

#[test]
fn moving_skips_folded_children() {
    let mut m = spec_model();
    let team = NodeKey::Team(nn("Payments"));
    m.selected = team.clone();
    press(&mut m, code(KeyCode::Left));
    press(&mut m, code(KeyCode::Down));
    assert_eq!(
        m.selected,
        NodeKey::Role(RoleKey {
            team: None,
            role: nn("Generalist"),
        })
    );
    // ← on an agent goes to its role.
    m.selected = NodeKey::Agent(n("squad-1"));
    press(&mut m, code(KeyCode::Left));
    assert_eq!(
        m.selected,
        NodeKey::Role(RoleKey {
            team: None,
            role: nn("Generalist"),
        })
    );
    assert!(!m.folded.contains(&m.selected));
}

#[test]
fn enter_on_an_agent_focuses_the_agent_pane() {
    let mut m = spec_model();
    assert_eq!(press(&mut m, code(KeyCode::Enter)), []);
    assert_eq!(m.focus.pane, Pane::Agent);
    let mut m = spec_model();
    m.selected = NodeKey::Duo;
    press(&mut m, code(KeyCode::Enter));
    assert_eq!(m.focus.pane, Pane::Agent);
}

#[test]
fn needs_you_arrows_move_its_cursor() {
    let mut m = spec_model();
    m.focus.pane = Pane::NeedsYou;
    press(&mut m, code(KeyCode::Down));
    assert_eq!(m.focus.needs_you_cursor, 1);
    press(&mut m, code(KeyCode::Down));
    assert_eq!(m.focus.needs_you_cursor, 1);
    press(&mut m, code(KeyCode::Up));
    press(&mut m, code(KeyCode::Up));
    assert_eq!(m.focus.needs_you_cursor, 0);
    // The tree's selection doesn't move, and the tree's keys don't act here.
    assert_eq!(m.selected, NodeKey::Agent(n("auth-service")));
    assert_eq!(map_key(&m, key('s')), None);
}

#[test]
fn esc_never_quits() {
    for pane in [Pane::Org, Pane::NeedsYou, Pane::Agent, Pane::Chat] {
        let mut m = spec_model();
        m.focus.pane = pane;
        assert!(!press(&mut m, code(KeyCode::Esc)).contains(&UiEffect::Quit));
    }
}

#[test]
fn esc_goes_back_to_the_org_pane() {
    for pane in [Pane::NeedsYou, Pane::Agent, Pane::Chat] {
        let mut m = spec_model();
        m.focus.pane = pane;
        assert_eq!(press(&mut m, code(KeyCode::Esc)), []);
        assert_eq!(m.focus.pane, Pane::Org, "from {pane:?}");
    }
    let mut m = spec_model();
    assert_eq!(press(&mut m, code(KeyCode::Esc)), []);
    assert_eq!(m.focus.pane, Pane::Org);
}

#[test]
fn esc_from_the_chat_keeps_the_draft() {
    let mut m = chat_focused();
    type_text(&mut m, "hi");
    press(&mut m, code(KeyCode::Esc));
    assert_eq!(m.focus.pane, Pane::Org);
    assert_eq!(m.chat_input.text(), "hi");
}

#[test]
fn letter_keys_type_in_chat() {
    let mut m = chat_focused();
    for c in ['q', 'w', ',', 'z', 's'] {
        assert_eq!(map_key(&m, key(c)), Some(Action::Char(c)));
        let effects = press(&mut m, key(c));
        assert!(effects.is_empty(), "{c}: {effects:?}");
        assert_eq!(m.dialog, None);
    }
    assert_eq!(m.chat_input.text(), "qw,zs");
    assert_eq!(m.focus.pane, Pane::Chat);
    // ctrl+c doesn't quit while typing.
    assert_eq!(map_key(&m, ctrl(KeyCode::Char('c'))), None);
    press(&mut m, code(KeyCode::Backspace));
    press(&mut m, code(KeyCode::Left));
    press(&mut m, code(KeyCode::Delete));
    assert_eq!(m.chat_input.text(), "qw,");
}

#[test]
fn paste_goes_into_the_focused_chat() {
    let mut m = chat_focused();
    type_text(&mut m, "a");
    super::paste(&mut m, "b c\nd");
    assert_eq!(m.chat_input.text(), "ab c\nd");
    // Elsewhere, with no form open, a paste is dropped as before.
    let mut m = spec_model();
    super::paste(&mut m, "x");
    assert_eq!(m.chat_input.text(), "");
}

#[test]
fn chat_resizing_leaves_room_for_banners() {
    let mut m = spec_model();
    m.screen = Rect::new(0, 0, 120, 36);
    m.org_error = Some(duohive_core::ports::OrgFileError {
        line: Some(1),
        message: "bad".to_owned(),
    });
    for _ in 0..40 {
        press(&mut m, ctrl(KeyCode::Up));
    }
    // One banner row: 36 - banner - header - footer - 6 agent rows - 6 chat rows.
    assert_eq!(m.chat_rows_extra, 21);
}

#[test]
fn duo_reply_comes_from_chat_lines() {
    // Phase 3: the core writes Duo's reply (Task 3.8); a turn end alone adds nothing.
    let mut m = chat_focused();
    set_duo(&mut m, AgentState::Working);
    m.apply(Event::LastReplyChanged {
        agent: n("Duo"),
        reply: Some("old".to_owned()),
    });
    m.apply(Event::AgentStatusChanged {
        agent: n("Duo"),
        status: status(AgentState::Idle, mins(0)),
    });
    assert!(m.chat.entries.is_empty());
    m.apply(Event::ChatLine(chat_entry(
        1,
        NOW,
        ChatKind::Duo,
        "this turn's reply",
    )));
    let screen = crate::fixtures::render_lines(&m, &crate::fixtures::ctx(), 120, 36).join("\n");
    assert!(screen.contains("Duo   this turn's reply"), "{screen}");
}

#[test]
fn dropped_text_goes_back_before_newly_typed_text() {
    let mut m = chat_focused();
    type_text(&mut m, "run the tests");
    press(&mut m, code(KeyCode::Enter));
    type_text(&mut m, "and lint");
    m.apply(Event::MessageDropped {
        id: duohive_core::inbox::MessageId(1),
        from: duohive_core::inbox::Sender::You,
        to: n("Duo"),
        text: "run the tests".to_owned(),
        reason: "Duo stopped before taking it".to_owned(),
    });
    assert_eq!(m.chat_input.text(), "run the tests\nand lint");
}

fn needs_item(name: &str, mins_ago: u64) -> duohive_core::event::NeedsYouItem {
    duohive_core::event::NeedsYouItem {
        agent: n(name),
        state: AgentState::Waiting,
        quiet: false,
        since: crate::fixtures::ago(mins(mins_ago)),
        excerpt: None,
        card: None,
    }
}

fn set_needs_you(m: &mut UiModel, names: &[&str]) {
    let items = names
        .iter()
        .enumerate()
        .map(|(i, name)| needs_item(name, 10 - u64::try_from(i).unwrap_or(0)))
        .collect();
    m.apply(Event::NeedsYouChanged(items));
}

#[test]
fn enter_selects_agent_and_focuses_agent_pane() {
    let mut m = spec_model();
    m.focus.pane = Pane::NeedsYou;
    m.focus.needs_you_cursor = 1;
    let effects = press(&mut m, code(KeyCode::Enter));
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
    assert_eq!(m.focus.pane, Pane::Agent);
    assert_eq!(m.focus.agent_mode, crate::focus::AgentMode::Selected);
    assert_eq!(
        effects,
        [UiEffect::Send(Command::ViewAgent {
            agent: n("billing-api")
        })]
    );
}

#[test]
fn enter_unfolds_parents() {
    let mut m = spec_model();
    m.folded.insert(NodeKey::Team(nn("Payments")));
    m.folded.insert(NodeKey::Role(RoleKey {
        team: Some(nn("Payments")),
        role: nn("Backend"),
    }));
    m.focus.pane = Pane::NeedsYou;
    m.focus.needs_you_cursor = 1;
    press(&mut m, code(KeyCode::Enter));
    assert!(m.folded.is_empty());
    assert_eq!(m.selected, NodeKey::Agent(n("billing-api")));
}

#[test]
fn enter_on_an_empty_list_does_nothing() {
    let mut m = spec_model();
    m.needs_you.clear();
    m.focus.pane = Pane::NeedsYou;
    assert_eq!(press(&mut m, code(KeyCode::Enter)), []);
    assert_eq!(m.focus.pane, Pane::NeedsYou);
}

#[test]
fn cursor_follows_agent_across_reorder() {
    let mut m = spec_model();
    set_needs_you(&mut m, &["squad-3", "billing-api", "auth-service"]);
    m.focus.needs_you_cursor = 1;
    set_needs_you(&mut m, &["auth-service", "squad-3", "billing-api"]);
    assert_eq!(m.focus.needs_you_cursor, 2);
}

#[test]
fn cursor_moves_to_neighbour_when_item_leaves() {
    let mut m = spec_model();
    set_needs_you(&mut m, &["squad-3", "billing-api", "auth-service"]);
    m.focus.needs_you_cursor = 1;
    set_needs_you(&mut m, &["squad-3", "auth-service"]);
    assert_eq!(m.focus.needs_you_cursor, 1);
    m.focus.needs_you_cursor = 1;
    set_needs_you(&mut m, &["squad-3"]);
    assert_eq!(m.focus.needs_you_cursor, 0);
    set_needs_you(&mut m, &[]);
    assert_eq!(m.focus.needs_you_cursor, 0);
}

#[test]
fn cursor_follows_agent_across_a_snapshot() {
    let mut m = spec_model();
    set_needs_you(&mut m, &["squad-3", "billing-api"]);
    m.focus.needs_you_cursor = 1;
    let s = Snapshot {
        org: m.org.clone(),
        agents: m.agents.clone(),
        needs_you: vec![needs_item("billing-api", 9), needs_item("squad-3", 5)],
        org_error: None,
        settings_error: None,
        reconnecting: 0,
        worktrees: Vec::new(),
        cards: Vec::new(),
        chat: Vec::new(),
        your_queued: Vec::new(),
        first_run: None,
        view_state: None,
    };
    m.apply(Event::Snapshot(Box::new(s)));
    assert_eq!(m.focus.needs_you_cursor, 0);
}

fn payments() -> NodeKey {
    NodeKey::Team(nn("Payments"))
}

fn backend() -> NodeKey {
    NodeKey::Role(RoleKey {
        team: Some(nn("Payments")),
        role: nn("Backend"),
    })
}

fn generalist() -> NodeKey {
    NodeKey::Role(RoleKey {
        team: None,
        role: nn("Generalist"),
    })
}

#[test]
fn left_on_an_unfolded_group_folds_it() {
    let mut m = spec_model();
    for key in [payments(), backend(), generalist()] {
        m.selected = key.clone();
        press(&mut m, code(KeyCode::Left));
        assert!(m.folded.contains(&key), "{key:?}");
        assert_eq!(m.selected, key, "the selection stays");
    }
}

#[test]
fn left_on_a_folded_group_or_an_agent_selects_the_parent() {
    let mut m = spec_model();
    m.folded.insert(backend());
    m.folded.insert(payments());
    m.folded.insert(generalist());
    // A role's parent is its team; a team's and a root role's is Duo.
    for (from, to) in [
        (backend(), payments()),
        (payments(), NodeKey::Duo),
        (generalist(), NodeKey::Duo),
    ] {
        m.selected = from;
        press(&mut m, code(KeyCode::Left));
        assert_eq!(m.selected, to);
    }
    m.selected = NodeKey::Agent(n("auth-service"));
    press(&mut m, code(KeyCode::Left));
    assert_eq!(m.selected, backend());
    m.selected = NodeKey::Duo;
    press(&mut m, code(KeyCode::Left));
    assert_eq!(m.selected, NodeKey::Duo);
}

#[test]
fn right_on_a_folded_group_unfolds_it() {
    let mut m = spec_model();
    m.folded.insert(payments());
    m.selected = payments();
    press(&mut m, code(KeyCode::Right));
    assert!(!m.folded.contains(&payments()));
    assert_eq!(m.selected, payments(), "unfolding does not move");
}

#[test]
fn right_on_an_unfolded_group_selects_its_first_child() {
    let mut m = spec_model();
    m.selected = payments();
    press(&mut m, code(KeyCode::Right));
    assert_eq!(m.selected, backend());
    press(&mut m, code(KeyCode::Right));
    assert_eq!(m.selected, NodeKey::Agent(n("auth-service")));
    m.selected = generalist();
    press(&mut m, code(KeyCode::Right));
    assert_eq!(m.selected, NodeKey::Agent(n("squad-1")));
}

#[test]
fn right_on_an_agent_or_duo_does_nothing() {
    let mut m = spec_model();
    for key in [NodeKey::Agent(n("auth-service")), NodeKey::Duo] {
        m.selected = key.clone();
        press(&mut m, code(KeyCode::Right));
        assert_eq!(m.selected, key);
        assert!(m.folded.is_empty());
    }
}

#[test]
fn right_on_an_unfolded_empty_role_does_nothing() {
    let mut m = spec_model();
    m.org.teams[0].roles[1].agents.clear();
    m.selected = qa_role();
    press(&mut m, code(KeyCode::Right));
    assert_eq!(m.selected, qa_role());
}
