//! The review card and a proposal's Why row (UI §4.14, LU.10).

use std::time::Duration;

use duohive_core::card::{Card, CardChange, CardId, CardSource, ReviewRow};
use duohive_core::time::Millis;
use ratatui::layout::Rect;

use crate::fixtures::{NOW, card, ctx, render_lines, spec_model, stop_card};
use crate::model::UiModel;

fn review_card(id: u64) -> Card {
    Card {
        source: CardSource::Review,
        ..card(
            id,
            NOW,
            CardChange::Review {
                tasks: 20,
                rows: vec![
                    ReviewRow {
                        role: "Backend".to_owned(),
                        tasks: 12,
                        stopped: 5,
                        errored: 0,
                        waits_centi: 150,
                    },
                    ReviewRow {
                        role: "Generalist".to_owned(),
                        tasks: 6,
                        stopped: 0,
                        errored: 0,
                        waits_centi: 50,
                    },
                ],
            },
        )
    }
}

fn with(c: Card, open: bool, w: u16, h: u16) -> UiModel {
    let mut m = spec_model();
    m.screen = Rect::new(0, 0, w, h);
    let id = c.id;
    crate::fixtures::raise(&mut m, c, Duration::from_secs(60));
    if open {
        assert!(crate::card_dialog::open(&mut m, id));
    }
    m
}

#[test]
fn the_review_card_dialog_matches_ui_4_14() {
    let m = with(review_card(1), true, 100, 30);
    let text = render_lines(&m, &ctx(), 100, 30).join("\n");
    insta::assert_snapshot!("review_card_100x30", text);
    for want in [
        "◆ Review your org? · 1 of 1",
        "20 tasks since the last review",
        "Backend",
        "5 stopped by you",
        "Duo will read these figures and propose up to 3 changes.",
        "DuoHive itself sends nothing anywhere.",
        "[ y Approve ]",
        "▌[ n Reject ]",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    // `e` is disabled and skipped, as on a stop card.
    assert!(!text.contains(" e edit"), "{text}");
}

#[test]
fn the_needs_you_row_reads_review_with_the_task_count() {
    let m = with(review_card(1), false, 120, 36);
    let text = render_lines(&m, &ctx(), 120, 36).join("\n");
    let row = text
        .lines()
        .find(|l| l.contains("review"))
        .expect("a review row");
    assert!(row.contains("Duo") && row.contains("20 tasks"), "{row}");
    assert!(!row.contains("approval"), "{row}");
    // Other cards still read approval.
    let m = with(stop_card(2, NOW), false, 120, 36);
    let text = render_lines(&m, &ctx(), 120, 36).join("\n");
    assert!(text.contains("approval"), "{text}");
}

#[test]
fn a_proposal_from_a_review_shows_a_why_row_cut_at_two_hundred_characters() {
    let reason = "Backend was stopped by you on 5 of 12 tasks ".repeat(8);
    assert!(reason.chars().count() > 200);
    let mut c = stop_card(3, Millis(NOW.0));
    c.reason = Some(reason);
    let m = with(c, true, 100, 30);
    let text = render_lines(&m, &ctx(), 100, 30).join("\n");
    assert!(text.contains("Why  Backend was stopped by you"), "{text}");
    let why: String = text
        .lines()
        .skip_while(|l| !l.contains("Why  "))
        .take_while(|l| !l.contains("[ y Approve ]"))
        .map(|l| l.trim_matches(|c: char| c == '│' || c == ' '))
        .collect::<Vec<_>>()
        .join(" ");
    let letters = why.chars().filter(|c| c.is_alphanumeric()).count();
    assert!(letters <= 200, "{letters}: {why}");
    assert!(why.contains('…'), "{why}");
    // No reason, no row.
    let m = with(stop_card(4, NOW), true, 100, 30);
    assert!(
        !render_lines(&m, &ctx(), 100, 30)
            .join("\n")
            .contains("Why  ")
    );
    let _ = CardId(0);
}

#[test]
fn an_errored_count_is_shown_on_its_own_line_inside_the_card() {
    let c = card(
        9,
        NOW,
        CardChange::Review {
            tasks: 20,
            rows: vec![ReviewRow {
                role: "Backend".to_owned(),
                tasks: 12,
                stopped: 5,
                errored: 2,
                waits_centi: 150,
            }],
        },
    );
    let m = with(c, true, 100, 30);
    let text = render_lines(&m, &ctx(), 100, 30).join("\n");
    assert!(text.contains("2 errored"), "{text}");
}
