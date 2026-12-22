//! The `?` key map and the bindings editor (UI §4.10, §4.11).

use duohive_core::org::NodeKey;
use duohive_core::testkit::n;

use crate::fixtures::{ctx, render_lines, spec_model};
use crate::focus::Pane;
use crate::input::{Action, update};
use crate::keymap::{ActionId, KeyMapState, KeysState, parse_binding};
use crate::model::Dialog;

fn help_model() -> crate::model::UiModel {
    let mut m = spec_model();
    m.dialog = Some(Dialog::KeyMap(KeyMapState::default()));
    // A terminal that tells shift+enter from enter, as in the spec's mock-up.
    m.keys_reported = true;
    m
}

fn editor_model() -> crate::model::UiModel {
    let mut m = spec_model();
    m.dialog = Some(Dialog::Keys(KeysState::default()));
    m
}

#[test]
fn help_lists_current_bindings() {
    let mut m = help_model();
    let binding = parse_binding("x").expect("x is a key");
    assert_eq!(m.keymap.rebind(ActionId::Zoom, binding), Ok(()));
    let text = render_lines(&m, &ctx(), 160, 48).join("\n");
    let row = text
        .lines()
        .find(|l| l.contains("zoom agent"))
        .expect("zoom agent row");
    assert!(row.contains('x'), "{row}");
    assert!(!row.contains("z zoom"), "{row}");
}

#[test]
fn key_map_160x48() {
    insta::assert_snapshot!(
        "key_map_160x48",
        render_lines(&help_model(), &ctx(), 160, 48).join("\n")
    );
}

#[test]
fn key_map_lists_the_card_dialog_keys_not_a_newest_card_key() {
    for (w, h) in [(160, 48), (100, 30)] {
        let text = render_lines(&help_model(), &ctx(), w, h).join("\n");
        assert!(text.contains("Card dialog"), "{w}x{h}\n{text}");
        assert!(text.contains("y e n"), "{w}x{h}\n{text}");
        assert!(!text.contains("newest card"), "{w}x{h}\n{text}");
    }
}

#[test]
fn key_map_100x30() {
    insta::assert_snapshot!(
        "key_map_100x30",
        render_lines(&help_model(), &ctx(), 100, 30).join("\n")
    );
}

#[test]
fn key_map_80x24() {
    insta::assert_snapshot!(
        "key_map_80x24",
        render_lines(&help_model(), &ctx(), 80, 24).join("\n")
    );
}

#[test]
fn keys_editor_80x24() {
    insta::assert_snapshot!(
        "keys_editor_80x24",
        render_lines(&editor_model(), &ctx(), 80, 24).join("\n")
    );
}

#[test]
fn keys_editor_conflict_notice() {
    let mut m = editor_model();
    m.dialog = Some(Dialog::Keys(KeysState {
        cursor: 0,
        notice: Some("s is already Stop · rebind that first".to_owned()),
        ..KeysState::default()
    }));
    insta::assert_snapshot!(
        "keys_editor_conflict_notice",
        render_lines(&m, &ctx(), 80, 24).join("\n")
    );
}

#[test]
fn keys_editor_ignored_settings_line() {
    let mut m = editor_model();
    m.keys_notices = vec!["ignored in settings.toml: nope · using the default".to_owned()];
    insta::assert_snapshot!(
        "keys_editor_ignored_settings_line",
        render_lines(&m, &ctx(), 80, 24).join("\n")
    );
}

#[test]
fn key_map_lists_r_in_the_org_column() {
    let wide = render_lines(&help_model(), &ctx(), 160, 48).join("\n");
    assert!(
        wide.lines().any(|l| l.contains("r     start / resume")),
        "{wide}"
    );
    insta::assert_snapshot!("key_map_resume_160x48", wide);
    // The narrow layout scrolls: scroll to the Org pane group.
    let mut m = help_model();
    m.dialog = Some(Dialog::KeyMap(KeyMapState { scroll: 12 }));
    let narrow = render_lines(&m, &ctx(), 80, 24).join("\n");
    assert!(narrow.contains("resume"), "{narrow}");
    insta::assert_snapshot!("key_map_resume_80x24", narrow);
}

#[test]
fn keys_screen_lists_resume_and_conflict_check_counts_it() {
    let m = editor_model();
    let at = ActionId::ALL
        .iter()
        .position(|a| *a == ActionId::Resume)
        .unwrap();
    assert_eq!(ActionId::ALL[at - 1], ActionId::StartStop);
    let mut m = m;
    m.dialog = Some(Dialog::Keys(KeysState {
        cursor: at,
        ..KeysState::default()
    }));
    let text = render_lines(&m, &ctx(), 80, 24).join("\n");
    assert!(text.contains("Resume"), "{text}");
    insta::assert_snapshot!("keys_editor_resume_80x24", text);
    // The conflict check counts it: `r` is taken in the Org pane, and `s` is refused for it.
    let mut km = crate::keymap::Keymap::default();
    assert_eq!(
        km.rebind(ActionId::Edit, parse_binding("r").unwrap()),
        Err(crate::keymap::RebindError::Conflict {
            key: "r".to_owned(),
            action: ActionId::Resume
        })
    );
    assert_eq!(
        km.rebind(ActionId::Resume, parse_binding("s").unwrap()),
        Err(crate::keymap::RebindError::Conflict {
            key: "s".to_owned(),
            action: ActionId::StartStop
        })
    );
    assert_eq!(ActionId::from_id("resume"), Some(ActionId::Resume));
    assert_eq!(ActionId::Resume.label(), "Resume");
}

#[test]
fn hints_follow_the_terminal() {
    let screens = |reported: bool| {
        let mut chat = spec_model();
        chat.keys_reported = reported;
        chat.focus.pane = Pane::Chat;
        for c in "/help".chars() {
            update(&mut chat, Action::Char(c));
        }
        update(&mut chat, Action::Esc);
        update(&mut chat, Action::Enter);
        let mut give = spec_model();
        give.keys_reported = reported;
        give.selected = NodeKey::Agent(n("pay-qa"));
        update(&mut give, Action::GiveWork);
        update(&mut give, Action::Char('x'));
        let mut help = help_model();
        help.keys_reported = reported;
        [("chat", chat), ("give work", give), ("key map", help)]
            .map(|(name, m)| (name, render_lines(&m, &ctx(), 160, 48).join("\n")))
    };
    for (reported, shown, hidden) in [
        (false, "alt+enter", "shift+enter"),
        (true, "shift+enter", "alt+enter"),
    ] {
        for (name, text) in screens(reported) {
            assert!(text.contains(shown), "{name} {reported}\n{text}");
            assert!(!text.contains(hidden), "{name} {reported}\n{text}");
        }
        let [(_, chat), ..] = screens(reported);
        // The footer, and the line `/help` printed.
        assert_eq!(chat.matches(shown).count(), 2, "{chat}");
    }
}

#[test]
fn the_keys_screen_says_when_the_terminal_cannot() {
    let note = "this terminal sends shift+enter as enter · alt+enter works";
    let mut m = editor_model();
    let screen = |m: &crate::model::UiModel| render_lines(m, &ctx(), 80, 24).join("\n");
    assert!(!screen(&m).contains(note), "only with New line selected");
    m.dialog = Some(Dialog::Keys(KeysState {
        cursor: ActionId::ALL.len() - 1,
        ..KeysState::default()
    }));
    let text = screen(&m);
    assert!(text.contains(note), "{text}");
    assert!(text.contains("▌ New line"), "{text}");
    m.keys_reported = true;
    assert!(!screen(&m).contains(note));
    m.keys_reported = false;
    let f2 = parse_binding("f2").expect("f2 is a key");
    assert_eq!(m.keymap.rebind(ActionId::NewLine, f2), Ok(()));
    assert!(!screen(&m).contains(note));
}
