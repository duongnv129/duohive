//! The Give work dialog's drawing on screens of any size (UI §4.5).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::give_work::{draw, task_area};
use crate::fixtures::{NOW, spec_model};
use crate::input::{Action, paste, update};
use crate::model::{Dialog, UiModel};
use crate::theme::Palette;

fn open() -> UiModel {
    let mut m = spec_model();
    m.focus.pane = crate::focus::Pane::Org;
    update(&mut m, Action::GiveWork);
    paste(&mut m, "a long 漢字 word\n\n");
    m
}

#[test]
fn draws_at_every_size_with_the_cursor_on_the_screen() {
    let m = open();
    let Some(Dialog::GiveWork(g)) = &m.dialog else {
        panic!("no Give work dialog");
    };
    for w in 1..=100 {
        for h in 1..=30 {
            let area = Rect::new(0, 0, w, h);
            let mut buf = Buffer::empty(area);
            let at = draw(&mut buf, area, (g, "esc"), NOW, &Palette::dark());
            assert!(at.is_none_or(|at| area.contains(at)), "{w}x{h}: {at:?}");
            assert!(task_area(area, g).height >= 1, "{w}x{h}");
        }
    }
}
