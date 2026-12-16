//! The main screen with the chat hidden and shown (UI §3, LU.9).

use std::time::Duration;

use duohive_core::time::Millis;
use ratatui::layout::Rect;

use super::{PaneAreas, pane_areas};
use crate::fixtures::{NOW, ctx, mins, raise, render_lines, spec_model, stop_card};
use crate::model::UiModel;

const SIZES: [(u16, u16); 3] = [(80, 24), (100, 30), (120, 36)];

/// The spec model with three cards waiting, Duo's last action line, and the chat shown or not.
fn screen(shown: bool, w: u16, h: u16) -> UiModel {
    let mut m = spec_model();
    m.screen = Rect::new(0, 0, w, h);
    m.settings.show_chat = shown;
    for id in 1..=3 {
        raise(&mut m, stop_card(id, NOW), Duration::from_secs(60 * id));
    }
    m.duo_line = Some(("→ stop squad-1   stopped".to_owned(), NOW));
    m
}

fn areas(m: &UiModel) -> PaneAreas {
    pane_areas(m).unwrap()
}

#[test]
fn hidden_the_agent_pane_takes_the_chats_rows_and_nothing_overflows() {
    for (w, h) in SIZES {
        let shown = areas(&screen(true, w, h));
        let hidden = areas(&screen(false, w, h));
        assert!(shown.chat.height > 0);
        assert_eq!(hidden.chat.height, 0, "{w}x{h}");
        assert_eq!(
            hidden.agent.height,
            shown.agent.height + shown.chat.height,
            "{w}x{h}"
        );
        assert_eq!(hidden.agent.bottom(), h - 1, "{w}x{h}");
        for shown in [false, true] {
            let lines = render_lines(&screen(shown, w, h), &ctx(), w, h);
            assert_eq!(lines.len(), usize::from(h));
            assert!(lines.iter().all(|l| l.chars().count() <= usize::from(w)));
        }
    }
}

#[test]
fn hidden_the_footer_ends_with_the_chat_hint_and_shows_duos_action_line_first() {
    for (w, h) in SIZES {
        let m = screen(false, w, h);
        let mut c = ctx();
        c.now = Millis(NOW.0 + 1_000);
        let footer = render_lines(&m, &c, w, h).pop().unwrap();
        assert!(footer.contains("→ stop squad-1   stopped"), "{footer}");
        // Four seconds on the line is gone and the hint is the footer's last words.
        c.now = Millis(NOW.0 + 4_000);
        let footer = render_lines(&m, &c, w, h).pop().unwrap();
        assert!(footer.trim_end().ends_with("c chat"), "{w}x{h}: {footer}");
        let shown = render_lines(&screen(true, w, h), &c, w, h).pop().unwrap();
        assert!(!shown.contains("c chat"), "{shown}");
    }
}

#[test]
fn chat_hidden_and_shown_snapshots() {
    for (w, h) in SIZES {
        for shown in [false, true] {
            let m = screen(shown, w, h);
            let mut c = ctx();
            c.now = Millis(NOW.0 + 1_000);
            let name = format!("{}_{w}x{h}", if shown { "shown" } else { "hidden" });
            insta::assert_snapshot!(name, render_lines(&m, &c, w, h).join("\n"));
        }
    }
    let _ = mins;
}
