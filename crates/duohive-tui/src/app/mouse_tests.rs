//! The wheel and clicks over a live agent in the app loop (P2-D25): to the agent when its
//! CLI took the mouse; else the wheel moves DuoHive's snapshot, typing too. Over a
//! `FakePaneView` on a paused clock.

use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use duohive_core::event::Event;
use duohive_core::testkit::{FakePaneView, PaneCall};
use duohive_core::view::{DragStep, PaneChunk, PaneInput, PaneKey, StreamId, Wheel};
use ratatui::layout::Rect;

use super::run_app_on;
use super::tests::{Harness, cfg_with_view, harness, key, resting_model, snapshot};
use crate::fixtures::lines_of;
use crate::focus::Pane;
use crate::model::UiModel;
use crate::render::pane_areas;
use crate::{AppConfig, InputEvent};

/// The harness's screen.
const W: u16 = 100;
const H: u16 = 30;
/// Turns mouse reporting on, with SGR encoding.
const MOUSE_ON: &[u8] = b"\x1b[?1000h\x1b[?1006h";

async fn sleep(n: u64) {
    tokio::time::sleep(Duration::from_millis(n)).await;
}

fn code(c: KeyCode) -> InputEvent {
    InputEvent::Key(KeyEvent::new(c, KeyModifiers::NONE))
}

fn ctrl(c: char) -> InputEvent {
    InputEvent::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL))
}

/// Where the live terminal is drawn, zoomed or not, for the resting model.
fn live_area(zoomed: bool) -> Rect {
    let mut m = resting_model();
    m.screen = Rect::new(0, 0, W, H);
    m.zoomed = zoomed;
    m.focus.pane = Pane::Agent;
    pane_areas(&m).unwrap().live
}

/// A wheel tick at the live area's cell (`dx`, `dy`).
fn wheel_at(up: bool, area: Rect, dx: u16, dy: u16) -> InputEvent {
    let kind = if up {
        MouseEventKind::ScrollUp
    } else {
        MouseEventKind::ScrollDown
    };
    InputEvent::Mouse(MouseEvent {
        kind,
        column: area.x + dx,
        row: area.y + dy,
        modifiers: KeyModifiers::NONE,
    })
}

fn wheel(up: bool) -> InputEvent {
    wheel_at(up, live_area(false), 4, 2)
}

fn history() -> Vec<u8> {
    let mut out: Vec<u8> = (1..=60)
        .flat_map(|i| format!("old {i}\n").into_bytes())
        .collect();
    out.extend_from_slice(b"LIVE\n");
    out
}

/// Runs the app on the resting model (Duo selected) while `driver` plays, then quits;
/// returns the last frame.
async fn run_with(view: &FakePaneView, driver: impl AsyncFnOnce(&mut Harness)) -> Vec<String> {
    run_ending(view, false, driver).await
}

/// [`run_with`], but ending by closing the input instead of quitting, so the last frame
/// keeps Typing mode (quitting needs `ctrl+q` first). Returns the agent pane's title row.
async fn title_after(view: &FakePaneView, driver: impl AsyncFnOnce(&mut Harness)) -> String {
    run_ending(view, true, driver).await[1].clone()
}

async fn run_ending(
    view: &FakePaneView,
    close: bool,
    driver: impl AsyncFnOnce(&mut Harness),
) -> Vec<String> {
    run_cfg(cfg_with_view(true, view), close, driver).await
}

/// [`run_ending`] with the app's whole configuration.
async fn run_cfg(
    cfg: AppConfig,
    close: bool,
    driver: impl AsyncFnOnce(&mut Harness),
) -> Vec<String> {
    let model: UiModel = resting_model();
    let (mut h, mut p) = harness();
    h.events.send(snapshot(&model)).unwrap();
    let app = run_app_on(
        &mut p.terminal,
        p.input,
        cfg,
        &mut p.events,
        p.commands,
        Some(p.first_frame),
    );
    let drive = async {
        (&mut h.first_frame).await.unwrap();
        driver(&mut h).await;
        // Let the history arrive and the next frame (at most 30 a second) be drawn.
        sleep(100).await;
        if close {
            let (closed, _) = tokio::sync::mpsc::channel(1);
            drop(std::mem::replace(&mut h.input, closed));
        } else {
            h.input.send(ctrl('q')).await.unwrap();
            h.input.send(key('q')).await.unwrap();
        }
    };
    let (result, ()) = tokio::join!(app, drive);
    match result {
        Ok(()) => assert!(!close),
        Err(e) => assert!(close && matches!(e, super::TuiError::InputClosed), "{e}"),
    }
    lines_of(p.terminal.backend().inner.buffer())
}

/// The stream's first frame: `prefix` then `LIVE`.
async fn reset(view: &FakePaneView, id: StreamId, prefix: &[u8]) {
    let bytes = [prefix, b"LIVE"].concat();
    let cursor = (4, 0);
    view.push(id, PaneChunk::Reset { bytes, cursor });
    sleep(50).await;
}

/// Opens Duo's stream with a `Reset` of `prefix` then `LIVE`, and focuses the agent pane.
async fn open_duo(h: &mut Harness, view: &FakePaneView, prefix: &[u8]) -> StreamId {
    sleep(150).await;
    let id = StreamId(1);
    reset(view, id, prefix).await;
    for _ in 0..2 {
        h.input.send(code(KeyCode::Tab)).await.unwrap();
    }
    id
}

async fn send(h: &mut Harness, e: InputEvent) {
    h.input.send(e).await.unwrap();
    sleep(20).await;
}

fn sent(view: &FakePaneView) -> Vec<PaneInput> {
    view.calls()
        .into_iter()
        .filter_map(|c| match c {
            PaneCall::Send(_, input) => Some(input),
            _ => None,
        })
        .collect()
}

fn asked_history(view: &FakePaneView) -> bool {
    view.calls()
        .iter()
        .any(|c| matches!(c, PaneCall::Scrollback(..)))
}

fn tick(wheel: Wheel) -> PaneInput {
    PaneInput::Mouse {
        wheel,
        col: 5,
        row: 3,
        sgr: true,
    }
}

#[tokio::test(start_paused = true)]
async fn wheel_goes_to_agent_that_wants_mouse_in_selected_and_typing() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, MOUSE_ON).await;
        send(h, wheel(true)).await;
        send(h, code(KeyCode::Enter)).await;
        send(h, wheel(false)).await;
        assert_eq!(sent(&view), [tick(Wheel::Up), tick(Wheel::Down)]);
        assert!(!asked_history(&view));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn pgup_goes_to_agent_that_wants_mouse_in_selected_and_typing() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, MOUSE_ON).await;
        send(h, code(KeyCode::PageUp)).await;
        send(h, code(KeyCode::Enter)).await;
        send(h, code(KeyCode::PageDown)).await;
        assert_eq!(
            sent(&view),
            [
                PaneInput::Key(PaneKey::PageUp),
                PaneInput::Key(PaneKey::PageDown)
            ]
        );
        assert!(!asked_history(&view));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn wheel_to_agent_in_zoom() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, MOUSE_ON).await;
        send(h, key('z')).await;
        sleep(200).await;
        send(h, wheel_at(true, live_area(true), 4, 2)).await;
        assert_eq!(sent(&view).last(), Some(&tick(Wheel::Up)));
    })
    .await;
}

const PRESS: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
const RELEASE: MouseEventKind = MouseEventKind::Up(MouseButton::Left);

/// The left button at the live area's cell (4, 2).
async fn button(h: &mut Harness, kind: MouseEventKind, area: Rect) {
    let ev = MouseEvent {
        kind,
        column: area.x + 4,
        row: area.y + 2,
        modifiers: KeyModifiers::NONE,
    };
    send(h, InputEvent::Mouse(ev)).await;
}

/// A press and a release there.
async fn click_at(h: &mut Harness, area: Rect) {
    button(h, PRESS, area).await;
    button(h, RELEASE, area).await;
}

const CLICKED: PaneInput = PaneInput::Click {
    col: 5,
    row: 3,
    sgr: true,
};

#[tokio::test(start_paused = true)]
async fn click_goes_to_agent_that_wants_mouse() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, MOUSE_ON).await;
        click_at(h, live_area(false)).await;
        assert_eq!(sent(&view), [CLICKED], "the click that starts typing");
        click_at(h, live_area(false)).await;
        assert_eq!(sent(&view), [CLICKED, CLICKED], "while typing");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn click_to_agent_in_zoom() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, MOUSE_ON).await;
        send(h, key('z')).await;
        sleep(200).await;
        click_at(h, live_area(true)).await;
        assert_eq!(sent(&view), [CLICKED]);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_press_before_the_terminal_shows_is_not_sent() {
    let view = FakePaneView::default();
    let lines = run_ending(&view, true, async |h: &mut Harness| {
        for _ in 0..2 {
            send(h, code(KeyCode::Tab)).await;
        }
        sleep(150).await;
        button(h, PRESS, live_area(false)).await;
        reset(&view, StreamId(1), MOUSE_ON).await;
        button(h, RELEASE, live_area(false)).await;
        assert_eq!(sent(&view), []);
    })
    .await;
    assert!(
        lines.join("\n").contains("TYPING"),
        "it still starts typing"
    );
}

#[tokio::test(start_paused = true)]
async fn a_press_on_a_stream_since_replaced_is_not_sent() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, MOUSE_ON).await;
        button(h, PRESS, live_area(false)).await;
        for done in [0, 2] {
            let ev = Event::RestoreProgress { total: 2, done };
            h.events.send(ev).unwrap();
            sleep(150).await;
        }
        reset(&view, StreamId(2), MOUSE_ON).await;
        button(h, RELEASE, live_area(false)).await;
        assert_eq!(sent(&view), []);
        click_at(h, live_area(false)).await;
        assert_eq!(sent(&view), [CLICKED], "a new click is");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn click_not_sent_without_mouse_reporting_or_while_scrolled() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    run_with(&view, async |h: &mut Harness| {
        let id = open_duo(h, &view, b"").await;
        click_at(h, live_area(false)).await;
        assert_eq!(sent(&view), [], "the CLI didn't ask for the mouse");
        send(h, wheel(true)).await;
        view.push(id, PaneChunk::Bytes(MOUSE_ON.to_vec()));
        sleep(20).await;
        click_at(h, live_area(false)).await;
        assert_eq!(sent(&view), [], "the pane shows old text");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn mouse_mode_change_in_live_output_switches_route() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    run_with(&view, async |h: &mut Harness| {
        let id = open_duo(h, &view, MOUSE_ON).await;
        view.push(id, PaneChunk::Bytes(b"\x1b[?1000l".to_vec()));
        sleep(20).await;
        send(h, wheel(true)).await;
        assert!(asked_history(&view));
        assert_eq!(sent(&view), []);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn wheel_up_freezes_snapshot_three_lines_per_tick() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let lines = run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, b"").await;
        send(h, wheel(true)).await;
        assert!(asked_history(&view));
    })
    .await;
    let text = lines.join("\n");
    assert!(lines[1].contains("· scroll"), "{}", lines[1]);
    assert!(text.contains("old 58"), "{text}");
    assert!(!text.contains("old 59") && !text.contains("LIVE"), "{text}");
}

#[tokio::test(start_paused = true)]
async fn wheel_down_past_bottom_returns_live() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let lines = run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, b"").await;
        send(h, wheel(true)).await;
        send(h, wheel(false)).await;
    })
    .await;
    assert!(!lines[1].contains("· scroll"), "{}", lines[1]);
    assert!(lines.join("\n").contains("LIVE"));
}

#[tokio::test(start_paused = true)]
async fn snapshot_fallback_in_zoom() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, b"").await;
        send(h, key('z')).await;
        sleep(200).await;
        send(h, wheel_at(true, live_area(true), 4, 2)).await;
        assert!(asked_history(&view));
    })
    .await;
}

/// Typing, then one wheel tick up into the snapshot.
async fn typing_scrolled(h: &mut Harness, view: &FakePaneView) {
    open_duo(h, view, b"").await;
    send(h, code(KeyCode::Enter)).await;
    send(h, wheel(true)).await;
    assert!(asked_history(view));
}

#[tokio::test(start_paused = true)]
async fn typing_scrolled_title_keeps_both_words() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let title = title_after(&view, async |h: &mut Harness| {
        typing_scrolled(h, &view).await;
    })
    .await;
    assert!(
        title.contains("TYPING") && title.contains("scroll"),
        "{title}"
    );
}

#[tokio::test(start_paused = true)]
async fn typing_wheel_past_bottom_returns_live_and_stays_typing() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let title = title_after(&view, async |h: &mut Harness| {
        typing_scrolled(h, &view).await;
        send(h, wheel(false)).await;
    })
    .await;
    assert!(
        title.contains("TYPING") && !title.contains("scroll"),
        "{title}"
    );
}

#[tokio::test(start_paused = true)]
async fn typing_scrolled_pgup_pages_snapshot() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let lines = run_with(&view, async |h: &mut Harness| {
        typing_scrolled(h, &view).await;
        send(h, code(KeyCode::PageUp)).await;
        assert_eq!(sent(&view), []);
    })
    .await;
    let text = lines.join("\n");
    assert!(!text.contains("old 58"), "{text}");
}

#[tokio::test(start_paused = true)]
async fn typing_scrolled_pgdn_past_bottom_returns_live_and_stays_typing() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let title = title_after(&view, async |h: &mut Harness| {
        typing_scrolled(h, &view).await;
        send(h, code(KeyCode::PageDown)).await;
        assert_eq!(sent(&view), []);
    })
    .await;
    assert!(
        title.contains("TYPING") && !title.contains("scroll"),
        "{title}"
    );
}

#[tokio::test(start_paused = true)]
async fn typing_scrolled_ctrl_q_leaves_typing_and_stays_scrolled() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let title = title_after(&view, async |h: &mut Harness| {
        typing_scrolled(h, &view).await;
        send(h, ctrl('q')).await;
    })
    .await;
    assert!(
        !title.contains("TYPING") && title.contains("scroll"),
        "{title}"
    );
}

#[tokio::test(start_paused = true)]
async fn typing_scrolled_key_returns_live_and_is_delivered() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let title = title_after(&view, async |h: &mut Harness| {
        typing_scrolled(h, &view).await;
        send(h, key('x')).await;
        assert_eq!(sent(&view), [PaneInput::Text("x".into())]);
    })
    .await;
    assert!(
        title.contains("TYPING") && !title.contains("scroll"),
        "{title}"
    );
}

#[tokio::test(start_paused = true)]
async fn typing_scrolled_paste_returns_live_and_is_delivered() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let title = title_after(&view, async |h: &mut Harness| {
        typing_scrolled(h, &view).await;
        send(h, InputEvent::Paste("hi".into())).await;
        assert_eq!(sent(&view), [PaneInput::Paste("hi".into())]);
    })
    .await;
    assert!(!title.contains("scroll"), "{title}");
}

#[tokio::test(start_paused = true)]
async fn typing_unscrolled_pgup_goes_to_agent() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, b"").await;
        send(h, code(KeyCode::Enter)).await;
        send(h, code(KeyCode::PageUp)).await;
        assert_eq!(sent(&view), [PaneInput::Key(PaneKey::PageUp)]);
        assert!(!asked_history(&view));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn mouse_reporting_turned_on_while_scrolled_keeps_snapshot() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let lines = run_with(&view, async |h: &mut Harness| {
        let id = open_duo(h, &view, b"").await;
        send(h, wheel(true)).await;
        view.push(id, PaneChunk::Bytes(MOUSE_ON.to_vec()));
        sleep(20).await;
        send(h, wheel(true)).await;
        assert_eq!(sent(&view), []);
    })
    .await;
    assert!(lines[1].contains("· scroll"), "{}", lines[1]);
}

#[tokio::test(start_paused = true)]
async fn wheel_with_no_live_stream_does_nothing() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        // Before the settle: no stream yet.
        send(h, wheel(true)).await;
        assert!(
            view.calls()
                .iter()
                .all(|c| !matches!(c, PaneCall::Send(..) | PaneCall::Scrollback(..)))
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn wheel_over_stopped_agent_does_nothing() {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    run_with(&view, async |h: &mut Harness| {
        let id = open_duo(h, &view, MOUSE_ON).await;
        view.close(id, "the window closed");
        sleep(20).await;
        send(h, wheel(true)).await;
        assert_eq!(sent(&view), []);
        assert!(!asked_history(&view));
    })
    .await;
}

/// Turns on reports of movement with the button down, with SGR encoding.
const DRAGS_ON: &[u8] = b"\x1b[?1002h\x1b[?1006h";

/// The left button's event at the live area's cell (`dx`, 2).
async fn left(h: &mut Harness, kind: MouseEventKind, dx: u16) {
    let area = live_area(false);
    let ev = MouseEvent {
        kind,
        column: area.x + dx,
        row: area.y + 2,
        modifiers: KeyModifiers::NONE,
    };
    send(h, InputEvent::Mouse(ev)).await;
}

const DRAG: MouseEventKind = MouseEventKind::Drag(MouseButton::Left);

/// The step the CLI gets for the live area's cell (`col - 1`, 2).
fn step(step: DragStep, col: u16) -> PaneInput {
    PaneInput::Drag {
        step,
        col,
        row: 3,
        sgr: true,
    }
}

#[tokio::test(start_paused = true)]
async fn a_drag_goes_to_an_agent_that_takes_it() {
    for mode in [1002, 1003] {
        let view = FakePaneView::default();
        let lines = run_with(&view, async |h: &mut Harness| {
            let on = format!("\x1b[?{mode}h\x1b[?1006h");
            open_duo(h, &view, on.as_bytes()).await;
            left(h, PRESS, 0).await;
            assert_eq!(sent(&view), [], "the press waits for a movement");
            left(h, DRAG, 2).await;
            left(h, DRAG, 3).await;
            left(h, RELEASE, 3).await;
            assert_eq!(
                sent(&view),
                [
                    step(DragStep::Press, 1),
                    step(DragStep::Move, 3),
                    step(DragStep::Move, 4),
                    step(DragStep::Release, 4)
                ]
            );
        })
        .await;
        assert!(!lines.join("\n").contains("copied"), "{mode}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_cli_that_stops_reporting_mid_drag_still_gets_the_release() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        let id = open_duo(h, &view, DRAGS_ON).await;
        left(h, PRESS, 0).await;
        left(h, DRAG, 2).await;
        view.push(id, PaneChunk::Bytes(b"\x1b[?1002l".to_vec()));
        sleep(20).await;
        left(h, DRAG, 3).await;
        left(h, RELEASE, 3).await;
        assert_eq!(
            sent(&view),
            [
                step(DragStep::Press, 1),
                step(DragStep::Move, 3),
                step(DragStep::Release, 4)
            ]
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_stream_replaced_mid_drag_ends_it() {
    let view = FakePaneView::default();
    run_with(&view, async |h: &mut Harness| {
        open_duo(h, &view, DRAGS_ON).await;
        left(h, PRESS, 0).await;
        left(h, DRAG, 2).await;
        for done in [0, 2] {
            let ev = Event::RestoreProgress { total: 2, done };
            h.events.send(ev).unwrap();
            sleep(150).await;
        }
        reset(&view, StreamId(2), DRAGS_ON).await;
        let before = sent(&view);
        left(h, DRAG, 3).await;
        left(h, RELEASE, 3).await;
        assert_eq!(sent(&view), before, "the view releases, not the app");
    })
    .await;
}

/// Drags over `LIVE`; `setup` readies the pane first. DuoHive must copy and send nothing.
async fn selects_locally(
    what: &str,
    over_ssh: bool,
    mode: &[u8],
    setup: impl AsyncFnOnce(&mut Harness, &FakePaneView, StreamId),
) {
    let view = FakePaneView::default();
    view.set_scrollback(history());
    let cfg = AppConfig {
        over_ssh,
        ..cfg_with_view(true, &view)
    };
    let lines = run_cfg(cfg, true, async |h: &mut Harness| {
        let id = open_duo(h, &view, mode).await;
        setup(h, &view, id).await;
        let area = live_area(false);
        for (kind, dx) in [(PRESS, 0), (DRAG, 3), (RELEASE, 3)] {
            let ev = MouseEvent {
                kind,
                column: area.x + dx,
                row: area.y,
                modifiers: KeyModifiers::NONE,
            };
            send(h, InputEvent::Mouse(ev)).await;
        }
        assert_eq!(sent(&view), [], "{what}");
    })
    .await;
    let text = lines.join("\n");
    assert!(text.contains("copied "), "{what}: {text}");
}

#[tokio::test(start_paused = true)]
async fn duohive_still_selects() {
    let nothing = async |_: &mut Harness, _: &FakePaneView, _: StreamId| {};
    selects_locally("mode 1000 only", false, MOUSE_ON, nothing).await;
    selects_locally("no mouse reporting", false, b"", nothing).await;
    selects_locally("over SSH", true, DRAGS_ON, nothing).await;
    selects_locally(
        "scrolled back",
        false,
        b"",
        async |h: &mut Harness, view: &FakePaneView, id: StreamId| {
            send(h, wheel(true)).await;
            view.push(id, PaneChunk::Bytes(DRAGS_ON.to_vec()));
            sleep(20).await;
        },
    )
    .await;
}
