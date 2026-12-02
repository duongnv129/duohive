//! The Settings frame (UI §4.10).

use duohive_core::ports::OrgFileError;
use duohive_core::settings::{Settings, Theme};

use crate::fixtures::{ctx, render_lines, spec_model};
use crate::forms::SettingsState;
use crate::model::{Dialog, UiModel};

fn shown() -> UiModel {
    let mut m = spec_model();
    m.settings = Settings {
        your_name: Some("Duong".to_owned()),
        theme: Theme::Auto,
        ..Settings::default()
    };
    m.settings.alerts.finished = false;
    m.dialog = Some(Dialog::Settings(SettingsState::default()));
    m
}

#[test]
fn settings_matches_the_spec() {
    let text = render_lines(&shown(), &ctx(), 100, 30).join("\n");
    for want in [
        "Settings · saved to settings.toml",
        "You",
        "Your name",
        "[ Duong ]",
        "Attention",
        "Quiet after",
        "[ 5 ] minutes",
        "Desktop alerts",
        "[x] needs you",
        "[ ] finished",
        "Look",
        "Theme",
        "[ auto ▾ ]",
        "Last reply [x]",
        "Reduce motion [ ]",
        "Restart",
        "[x] Resume working, waiting or starting agents after a restart",
        "org defaults and Duo: e on the Duo row (Edit org)",
        "Keys",
        "[ Edit key bindings → ]",
        "changes save immediately · esc back",
    ] {
        assert!(text.contains(want), "missing {want:?} in\n{text}");
    }
}

#[test]
fn broken_file_is_said_in_the_dialog() {
    let mut m = shown();
    m.settings_error = Some(OrgFileError {
        line: Some(3),
        message: "invalid type".to_owned(),
    });
    let text = render_lines(&m, &ctx(), 100, 30).join("\n");
    assert!(text.contains("settings.toml has an error · changes last until DuoHive quits"));
}

#[test]
fn settings_snapshots() {
    let m = shown();
    for (name, w, h) in [("settings_80x24", 80, 24), ("settings_160x48", 160, 48)] {
        insta::assert_snapshot!(name, render_lines(&m, &ctx(), w, h).join("\n"));
    }
}

#[test]
fn settings_footer_lists_its_keys() {
    use crate::forms::SettingsRow;
    let footer = |m: &UiModel, w, h| {
        render_lines(m, &ctx(), w, h)
            .last()
            .unwrap()
            .trim_end()
            .to_owned()
    };
    let mut m = shown();
    // Your name: a text box, nothing to step.
    for (w, h) in [(80, 24), (160, 48)] {
        assert_eq!(footer(&m, w, h), " ↑↓ move · space change · esc back");
    }
    // Quiet after and Theme step with ←→.
    for row in [SettingsRow::Quiet, SettingsRow::Theme] {
        m.dialog = Some(Dialog::Settings(SettingsState {
            row,
            ..SettingsState::default()
        }));
        assert_eq!(
            footer(&m, 80, 24),
            " ↑↓ move · space change · ←→ step · esc back"
        );
    }
    // A box open for typing.
    m.dialog = Some(Dialog::Settings(SettingsState {
        editing: Some(crate::forms::LineEdit::new("Duong")),
        ..SettingsState::default()
    }));
    assert_eq!(footer(&m, 80, 24), " enter save · esc cancel");
}

#[test]
fn org_note_sits_under_an_org_heading() {
    for (w, h) in [(80, 24), (100, 30), (160, 48)] {
        let lines: Vec<String> = render_lines(&shown(), &ctx(), w, h);
        let col = |line: &str, word: &str| {
            line.find(word)
                .map(|at| line[..at].chars().count())
                .unwrap()
        };
        let you = lines.iter().find(|l| l.contains("│  You ")).unwrap();
        let org = lines
            .iter()
            .position(|l| l.contains("│  Org "))
            .unwrap_or_else(|| panic!("no Org heading at {w}x{h}"));
        // A heading like You, Attention and Look, with the note under it.
        assert_eq!(col(&lines[org], "Org"), col(you, "You"), "{w}x{h}");
        assert!(
            lines[org + 1].contains("org defaults and Duo: e on the Duo row (Edit org)"),
            "{w}x{h}: {}",
            lines[org + 1]
        );
    }
}

#[test]
fn settings_has_no_org_layout_row() {
    let text = render_lines(&shown(), &ctx(), 100, 30).join("\n");
    assert!(!text.contains("Org layout"), "{text}");
}

#[test]
fn settings_row_reads_last_reply_and_reduce_motion_follows_it() {
    let text = render_lines(&shown(), &ctx(), 100, 30).join("\n");
    assert!(text.contains("Last reply [x]  Reduce motion [ ]"), "{text}");
    assert!(!text.contains("under agents"), "{text}");
}
