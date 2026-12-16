//! Settings' Learn section (UI §4.10, §4.14, LU.10).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use duohive_core::command::Command;

use super::{UiEffect, map_key, update};
use crate::fixtures::{ctx, render_lines, spec_model};
use crate::forms::SettingsRow;
use crate::model::{Dialog, UiModel};

fn code(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}

fn press(m: &mut UiModel, k: KeyEvent) -> Vec<UiEffect> {
    match map_key(m, k) {
        Some(a) => update(m, a),
        None => Vec::new(),
    }
}

fn open_at(row: SettingsRow) -> UiModel {
    let mut m = spec_model();
    press(
        &mut m,
        KeyEvent::new(KeyCode::Char(','), KeyModifiers::NONE),
    );
    let at = |r: SettingsRow| SettingsRow::ALL.iter().position(|x| *x == r).unwrap();
    for _ in 0..at(row) {
        press(&mut m, code(KeyCode::Down));
    }
    let Some(Dialog::Settings(s)) = &m.dialog else {
        panic!("settings not open");
    };
    assert_eq!(s.row, row);
    m
}

#[test]
fn settings_learn_rows_toggle_record_usage_and_offer_reviews() {
    let mut m = open_at(SettingsRow::RecordUsage);
    let before = m.settings.record_usage;
    let out = press(&mut m, code(KeyCode::Enter));
    assert_eq!(m.settings.record_usage, !before);
    assert!(
        matches!(out.as_slice(), [UiEffect::Send(Command::UpdateSettings(s))] if s.record_usage == !before)
    );
    let mut m = open_at(SettingsRow::OfferReviews);
    let before = m.settings.offer_reviews;
    press(&mut m, code(KeyCode::Enter));
    assert_eq!(m.settings.offer_reviews, !before);
    // The screen shows the section.
    m.screen = ratatui::layout::Rect::new(0, 0, 100, 30);
    let text = render_lines(&m, &ctx(), 100, 30).join("\n");
    for want in [
        "Learn",
        "Record usage on this machine",
        "Offer a review every 20 tasks",
        "[ Review now ]",
        "[ Erase recorded data… ]",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
}

#[test]
fn review_now_sends_the_command() {
    let mut m = open_at(SettingsRow::ReviewNow);
    let out = press(&mut m, code(KeyCode::Enter));
    assert_eq!(out, [UiEffect::Send(Command::ReviewNow)]);
}

#[test]
fn erase_asks_first_and_clears_after_yes() {
    let mut m = open_at(SettingsRow::EraseData);
    let out = press(&mut m, code(KeyCode::Enter));
    assert_eq!(out, []);
    let Some(Dialog::Confirm(c)) = &m.dialog else {
        panic!("no confirmation: {:?}", m.dialog);
    };
    assert_eq!(c.title, "Erase recorded data?");
    assert!(!c.focus_yes, "opens on Cancel");
    // No: nothing is sent.
    assert_eq!(
        press(
            &mut m,
            KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE)
        ),
        []
    );
    let mut m = open_at(SettingsRow::EraseData);
    press(&mut m, code(KeyCode::Enter));
    let out = press(
        &mut m,
        KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
    );
    assert_eq!(out, [UiEffect::Send(Command::EraseUsage)]);
}
