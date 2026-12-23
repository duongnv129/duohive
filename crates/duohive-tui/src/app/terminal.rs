//! The real terminal: raw mode, the alternate screen and a panic hook that restores them;
//! a reader thread that forwards crossterm input, and pauses while the editor has the tty.

use std::io::{self, Write, stdout};
use std::mem::ManuallyDrop;
use std::process::{Command as Process, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags,
    MouseEventKind, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
    supports_keyboard_enhancement,
};
use duohive_core::command::Command;
use duohive_core::event::Event;
use tokio::sync::{mpsc, oneshot};

use super::{AppConfig, InputEvent, QuitSignals, TerminalHost, TuiError, quits_blocking, run_loop};
use crate::render::{BlockingScreen, render_blocking};

/// How often the reader thread looks for a pause request between reads.
const POLL: Duration = Duration::from_millis(50);
/// How long to wait for the reader to park before handing the tty over anyway.
const PARK_WAIT: Duration = Duration::from_secs(1);
const INPUT_QUEUE: usize = 64;
/// How long to wait for more input while dropping what the terminal already sent.
const DRAIN_WAIT: Duration = Duration::from_millis(50);
/// The most events dropped in one drain, so a stuck terminal can't hold it forever.
const DRAIN_MAX: usize = 1_000;

/// The terminal holds a keyboard mode DuoHive pushed. Popping is not idempotent as the other
/// modes are: a second pop would take the mode of the program that started DuoHive.
static KEYS_PUSHED: AtomicBool = AtomicBool::new(false);

/// Requests to the reader thread.
enum Gate {
    Pause,
    Resume,
    Stop,
}

/// The app on the real terminal. The terminal is restored on exit and, through ratatui's
/// panic hook, on panic (which also sets `cfg.halted`, so nothing is drawn after it).
/// `signals` quit like `q`. `events` and `signals` are lent, so the caller keeps its
/// handle (and shuts it down) and its signal listeners afterwards.
pub async fn run_app(
    cfg: AppConfig,
    events: &mut mpsc::UnboundedReceiver<Event>,
    commands: mpsc::Sender<Command>,
    first_frame: Option<oneshot::Sender<()>>,
    signals: &mut QuitSignals,
) -> Result<(), TuiError> {
    // Never dropped, on any path (a return, a panic unwinding through here, or the
    // caller dropping this future): `Terminal`'s Drop shows a hidden cursor and reports
    // a failure with `eprintln!`, which panics when the terminal (and stderr) is gone,
    // as after a SIGHUP, and inside the panic hook aborts before the orderly shutdown.
    let mut terminal = match ratatui::try_init() {
        Ok(t) => ManuallyDrop::new(t),
        Err(e) => {
            // Raw mode may be on even though the alternate screen failed.
            let _ = ratatui::try_restore();
            return Err(e.into());
        }
    };
    // Pasted text arrives whole, so a newline in it never reads as enter (forms); the
    // wheel and clicks arrive as mouse events (P2-D25).
    let _ = input_modes_on(&mut stdout(), &KEYS_PUSHED);
    restore_paste_on_panic(Arc::clone(&cfg.halted));
    let (input_tx, input_rx) = mpsc::channel(INPUT_QUEUE);
    let (gate_tx, gate_rx) = std_mpsc::channel();
    let (ack_tx, ack_rx) = std_mpsc::channel();
    let reader = thread::Builder::new()
        .name("duohive-input".to_owned())
        .spawn(move || read_input(&input_tx, &gate_rx, &ack_tx));
    let result = match reader {
        Ok(_) => {
            let host: Arc<dyn TerminalHost> = Arc::new(CrosstermHost {
                gate: Mutex::new(gate_tx.clone()),
                parked: Mutex::new(ack_rx),
            });
            run_loop(
                &mut terminal,
                input_rx,
                cfg,
                events,
                commands,
                first_frame,
                host,
                signals,
            )
            .await
        }
        Err(e) => Err(e.into()),
    };
    // The reader may already be gone; it ends within one poll either way.
    let _ = gate_tx.send(Gate::Stop);
    // What the `Terminal`'s Drop would do, with errors ignored rather than printed.
    let _ = release_input(&mut stdout(), drain_input, || Ok(()));
    let _ = execute!(stdout(), Show);
    let restored = ratatui::try_restore();
    if signals.hung_up() {
        // A closed terminal can't be restored (the attempt only returns errors); a
        // `kill -HUP` on a live one just was. Either way this is a quit.
        return result;
    }
    result.and(restored.map_err(TuiError::from))
}

/// Puts the terminal back (bracketed paste and the mouse off, raw mode off, main screen)
/// for a caller that stopped [`run_app`] without letting it finish. Harmless when already
/// restored.
pub fn restore_terminal() {
    let _ = input_modes_off(&mut stdout(), &KEYS_PUSHED);
    let _ = ratatui::try_restore();
}

/// Shows a blocking screen (tmux missing, Task 23) until `q` or `ctrl+c`, redrawing on
/// resize; blocking, so run it off the async executor.
///
/// # Errors
/// The terminal cannot be set up, drawn on, read or restored.
pub fn show_blocking(screen: &BlockingScreen) -> Result<(), TuiError> {
    // Never dropped, as in `run_app`.
    let mut terminal = match ratatui::try_init() {
        Ok(t) => ManuallyDrop::new(t),
        Err(e) => {
            let _ = ratatui::try_restore();
            return Err(e.into());
        }
    };
    let result = blocking_loop(&mut terminal, screen);
    let _ = execute!(stdout(), Show);
    let restored = ratatui::try_restore();
    result.and(restored.map_err(TuiError::from))
}

fn blocking_loop(
    terminal: &mut ratatui::DefaultTerminal,
    screen: &BlockingScreen,
) -> Result<(), TuiError> {
    loop {
        terminal
            .draw(|f| render_blocking(f, screen))
            .map_err(|e| TuiError::Terminal(e.to_string()))?;
        loop {
            match event::read()? {
                TermEvent::Key(k) if k.kind != KeyEventKind::Release && quits_blocking(&k) => {
                    return Ok(());
                }
                TermEvent::Resize(..) => break,
                _ => {}
            }
        }
    }
}

/// Wraps the panic hook (ratatui's, which restores raw mode and the screen) so a panic
/// first stops drawing (`halted`), and also turns bracketed paste and the mouse off;
/// otherwise the shell would get pastes wrapped in escapes, and mouse reports.
fn restore_paste_on_panic(halted: Arc<AtomicBool>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        halted.store(true, Ordering::SeqCst);
        let _ = input_modes_off(&mut stdout(), &KEYS_PUSHED);
        previous(info);
    }));
}

/// Keys held with these are the terminal's or the system's (`cmd+k`), never typed text.
const SYSTEM_MODS: KeyModifiers = KeyModifiers::SUPER
    .union(KeyModifiers::HYPER)
    .union(KeyModifiers::META);

/// Forwards key presses and resizes until stopped, the app is gone or the terminal fails.
fn read_input(
    tx: &mpsc::Sender<InputEvent>,
    gate: &std_mpsc::Receiver<Gate>,
    parked: &std_mpsc::Sender<()>,
) {
    // Asked here because only this thread reads events, so the answer can't be taken by
    // another reader; the first frame doesn't wait for it. No answer means no.
    let reported = supports_keyboard_enhancement().unwrap_or(false);
    if tx
        .blocking_send(InputEvent::KeysReported(reported))
        .is_err()
    {
        return;
    }
    loop {
        match gate.try_recv() {
            Ok(Gate::Pause) => {
                if !park(gate, parked) {
                    return;
                }
                continue;
            }
            Ok(Gate::Resume) | Err(std_mpsc::TryRecvError::Empty) => {}
            Ok(Gate::Stop) | Err(std_mpsc::TryRecvError::Disconnected) => return,
        }
        match event::poll(POLL) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(_) => return,
        }
        let input = match event::read() {
            Ok(ev) => match to_input(ev) {
                Some(input) => input,
                None => continue,
            },
            Err(_) => return,
        };
        if tx.blocking_send(input).is_err() {
            return;
        }
    }
}

/// What the loop gets for a terminal event: key presses, resizes, pastes, and the
/// wheel and button presses and releases. Movement and drags are dropped here, so a
/// moving pointer can't fill the input queue (crossterm reports every motion).
fn to_input(ev: TermEvent) -> Option<InputEvent> {
    match ev {
        TermEvent::Key(k) if k.modifiers.intersects(SYSTEM_MODS) => None,
        TermEvent::Key(k) if k.kind != KeyEventKind::Release => {
            Some(InputEvent::Key(shift_as_modifier(k)))
        }
        TermEvent::Resize(w, h) => Some(InputEvent::Resize(w, h)),
        TermEvent::Paste(text) => Some(InputEvent::Paste(text)),
        TermEvent::Mouse(m) => match m.kind {
            // `Moved` fires on every pointer motion and would fill the queue; a drag only fires
            // with a button held, which a node or chat-edge drag needs (UI §5).
            MouseEventKind::Moved => None,
            _ => Some(InputEvent::Mouse(m)),
        },
        _ => None,
    }
}

/// A terminal that reports the shifted character sends `ctrl+shift+n` as `ctrl` and `N`; the
/// key map reads it as `ctrl`, `shift` and `n`.
fn shift_as_modifier(mut k: KeyEvent) -> KeyEvent {
    if let KeyCode::Char(c) = k.code
        && c.is_ascii_uppercase()
        && k.modifiers.contains(KeyModifiers::CONTROL)
    {
        k.code = KeyCode::Char(c.to_ascii_lowercase());
        k.modifiers.insert(KeyModifiers::SHIFT);
    }
    k
}

/// Turns on bracketed paste, mouse reporting and, where the terminal can, telling
/// `shift+enter` from `enter` and naming shifted characters (others ignore it). The terminal
/// keeps the last one per screen, so this runs on the alternate screen and
/// [`input_modes_off`] before leaving it.
fn input_modes_on(w: &mut impl Write, pushed: &AtomicBool) -> io::Result<()> {
    pushed.store(true, Ordering::SeqCst);
    execute!(
        w,
        EnableBracketedPaste,
        EnableMouseCapture,
        PushKeyboardEnhancementFlags(
            KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
        )
    )
}

/// Turns paste and the mouse off, drops the input the terminal already sent (mouse
/// reports still in flight, a touchpad's momentum included), then runs `raw_off`; in
/// that order, so neither the shell nor `$EDITOR` gets a mouse report (P2-D25).
fn release_input(
    w: &mut impl Write,
    drain: impl FnOnce(),
    raw_off: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    input_modes_off(w, &KEYS_PUSHED)?;
    drain();
    raw_off()
}

/// Reads and drops every event already sent, waiting [`DRAIN_WAIT`] for stragglers.
fn drain_input() {
    for _ in 0..DRAIN_MAX {
        match event::poll(DRAIN_WAIT) {
            Ok(true) if event::read().is_ok() => {}
            _ => return,
        }
    }
}

/// Turns off what [`input_modes_on`] turned on; harmless when it is already off.
fn input_modes_off(w: &mut impl Write, pushed: &AtomicBool) -> io::Result<()> {
    if pushed.swap(false, Ordering::SeqCst) {
        execute!(w, PopKeyboardEnhancementFlags)?;
    }
    execute!(w, DisableBracketedPaste, DisableMouseCapture)
}

/// Says it is parked, then waits for `Resume`; `false` when it should stop instead.
fn park(gate: &std_mpsc::Receiver<Gate>, parked: &std_mpsc::Sender<()>) -> bool {
    // The host may have given up waiting; it resumes us all the same.
    let _ = parked.send(());
    loop {
        match gate.recv() {
            Ok(Gate::Resume) => return true,
            Ok(Gate::Pause) => {
                let _ = parked.send(());
            }
            Ok(Gate::Stop) | Err(_) => return false,
        }
    }
}

/// Parks the reader, leaves raw mode and the alternate screen, runs the program, and
/// restores both before letting the reader go on.
struct CrosstermHost {
    gate: Mutex<std_mpsc::Sender<Gate>>,
    parked: Mutex<std_mpsc::Receiver<()>>,
}

impl CrosstermHost {
    fn tell(&self, g: Gate) {
        if let Ok(gate) = self.gate.lock() {
            // A reader that is gone has nothing to pause.
            let _ = gate.send(g);
        }
    }
}

impl TerminalHost for CrosstermHost {
    fn hand_over(&self, mut cmd: Process) -> io::Result<ExitStatus> {
        let parked = self.parked.lock();
        if let Ok(parked) = &parked {
            // A late answer from an earlier hand-over must not count as this one's.
            while parked.try_recv().is_ok() {}
        }
        self.tell(Gate::Pause);
        if let Ok(parked) = &parked {
            // On a timeout the editor still runs; the reader stops at its next poll.
            let _ = parked.recv_timeout(PARK_WAIT);
        }
        let ran = suspend().and_then(|()| cmd.status());
        let back = resume();
        self.tell(Gate::Resume);
        back.and(ran)
    }

    fn copy(&self, text: &str) {
        copy_to_clipboard(&mut stdout(), text);
    }
}

/// Puts `text` on the clipboard: through the terminal (OSC 52, which iTerm2 honours once
/// "Applications in terminal may access clipboard" is on) and through the system's own
/// tool (`pbcopy`, `wl-copy` or `xclip`), whichever works. Failures are silent: a copy
/// that does not land must not break the screen.
fn copy_to_clipboard(w: &mut impl Write, text: &str) {
    let _ = write!(w, "\x1b]52;c;{}\x07", base64(text.as_bytes()));
    let _ = w.flush();
    let tools: [(&str, &[&str]); 3] = [
        ("pbcopy", &[]),
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
    ];
    for (tool, args) in tools {
        let spawned = Process::new(tool)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = spawned else { continue };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        if child.wait().is_ok_and(|s| s.success()) {
            return;
        }
    }
}

/// Standard base64 with padding (OSC 52's payload).
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(TABLE[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn suspend() -> io::Result<()> {
    release_input(&mut stdout(), drain_input, disable_raw_mode)?;
    execute!(stdout(), LeaveAlternateScreen, Show)
}

fn resume() -> io::Result<()> {
    execute!(stdout(), EnterAlternateScreen)?;
    input_modes_on(&mut stdout(), &KEYS_PUSHED)?;
    execute!(stdout(), Hide)?;
    enable_raw_mode()
}

#[cfg(test)]
mod tests {
    use crossterm::event::{MouseButton, MouseEvent};

    use super::*;

    fn mouse(kind: MouseEventKind) -> TermEvent {
        TermEvent::Mouse(MouseEvent {
            kind,
            column: 3,
            row: 4,
            modifiers: KeyModifiers::NONE,
        })
    }

    #[test]
    fn drag_events_are_forwarded_and_moved_stays_dropped() {
        assert_eq!(to_input(mouse(MouseEventKind::Moved)), None);
        let TermEvent::Mouse(drag) = mouse(MouseEventKind::Drag(MouseButton::Left)) else {
            unreachable!()
        };
        assert_eq!(
            to_input(TermEvent::Mouse(drag)),
            Some(InputEvent::Mouse(drag))
        );
        let TermEvent::Mouse(up) = mouse(MouseEventKind::ScrollUp) else {
            unreachable!()
        };
        assert_eq!(to_input(TermEvent::Mouse(up)), Some(InputEvent::Mouse(up)));
        let TermEvent::Mouse(down) = mouse(MouseEventKind::Down(MouseButton::Left)) else {
            unreachable!()
        };
        assert_eq!(
            to_input(TermEvent::Mouse(down)),
            Some(InputEvent::Mouse(down))
        );
    }

    #[test]
    fn input_modes_push_and_pop_the_keyboard_flags() {
        let mut on = Vec::new();
        input_modes_on(&mut on, &AtomicBool::new(false)).unwrap();
        assert!(String::from_utf8(on).unwrap().contains("\x1b[>5u"));
        let mut off = Vec::new();
        input_modes_off(&mut off, &AtomicBool::new(true)).unwrap();
        assert!(String::from_utf8(off).unwrap().contains("\x1b[<1u"));
    }

    #[test]
    fn the_keyboard_flags_are_popped_once_for_each_push() {
        let pushed = AtomicBool::new(false);
        let off = || {
            let mut out = Vec::new();
            input_modes_off(&mut out, &pushed).unwrap();
            String::from_utf8(out).unwrap()
        };
        assert!(!off().contains("\x1b[<1u"), "nothing pushed yet");
        // Twice: at start-up, then again after `$EDITOR`.
        for _ in 0..2 {
            input_modes_on(&mut Vec::new(), &pushed).unwrap();
            assert!(off().contains("\x1b[<1u"));
            // The panic hook, then `restore_terminal`.
            let again = off();
            assert!(!again.contains("\x1b[<1u"), "{again:?}");
            assert!(again.contains("\x1b[?2004l"), "{again:?}");
        }
    }

    #[test]
    fn ctrl_with_a_capital_is_ctrl_shift_and_the_letter() {
        let key = |c, mods| TermEvent::Key(KeyEvent::new(KeyCode::Char(c), mods));
        // `KeyEvent`'s own equality ignores the difference, so compare the fields.
        let Some(InputEvent::Key(k)) = to_input(key('N', KeyModifiers::CONTROL)) else {
            panic!("no key");
        };
        assert_eq!(k.code, KeyCode::Char('n'));
        assert_eq!(k.modifiers, KeyModifiers::CONTROL | KeyModifiers::SHIFT);
        // Without ctrl, the character stays as the terminal typed it.
        let alt = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::ALT);
        assert_eq!(to_input(TermEvent::Key(alt)), Some(InputEvent::Key(alt)));
    }

    #[test]
    fn keys_held_with_the_command_key_are_dropped() {
        let key = |mods| TermEvent::Key(KeyEvent::new(KeyCode::Char('k'), mods));
        assert_eq!(to_input(key(KeyModifiers::SUPER)), None);
        assert_eq!(
            to_input(key(KeyModifiers::SUPER | KeyModifiers::SHIFT)),
            None
        );
        assert!(to_input(key(KeyModifiers::CONTROL)).is_some());
    }

    #[test]
    fn release_input_turns_mouse_off_then_drains_then_leaves_raw_mode() {
        use std::cell::RefCell;
        let steps = RefCell::new(Vec::new());
        let mut out = Vec::new();
        release_input(
            &mut out,
            || steps.borrow_mut().push("drain"),
            || {
                steps.borrow_mut().push("raw off");
                Ok(())
            },
        )
        .unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(
            out.contains("\x1b[?1000l") && out.contains("\x1b[?2004l"),
            "{out:?}"
        );
        assert_eq!(*steps.borrow(), ["drain", "raw off"]);
    }

    #[test]
    fn base64_matches_the_standard_vectors() {
        for (plain, coded) in [
            ("", ""),
            ("a", "YQ=="),
            ("ab", "YWI="),
            ("abc", "YWJj"),
            ("abcd", "YWJjZA=="),
            ("abcde", "YWJjZGU="),
            ("abcdef", "YWJjZGVm"),
        ] {
            assert_eq!(base64(plain.as_bytes()), coded, "{plain:?}");
        }
    }

    #[test]
    fn mouse_capture_off_on_exit_restore_panic_and_editor_and_back_on_after_editor() {
        let mut on = Vec::new();
        input_modes_on(&mut on, &AtomicBool::new(false)).unwrap();
        let on = String::from_utf8(on).unwrap();
        assert!(
            on.contains("\x1b[?2004h") && on.contains("\x1b[?1000h"),
            "{on:?}"
        );
        let mut off = Vec::new();
        input_modes_off(&mut off, &AtomicBool::new(true)).unwrap();
        let off = String::from_utf8(off).unwrap();
        assert!(
            off.contains("\x1b[?2004l") && off.contains("\x1b[?1000l"),
            "{off:?}"
        );
        // Every path that turns paste on or off (start-up, exit, restore_terminal, the
        // panic hook, suspend and resume around the editor) goes through these two.
        let source = include_str!("terminal.rs");
        let body = &source[..source.find("#[cfg(test)]").unwrap()];
        // The two imports, then once in each helper.
        assert_eq!(
            body.matches("BracketedPaste").count(),
            4,
            "paste named outside the helpers"
        );
        assert_eq!(
            body.matches("input_modes_off(").count(),
            4,
            "release, restore, panic + fn"
        );
        assert_eq!(
            body.matches("release_input(").count(),
            3,
            "exit, suspend + fn"
        );
        assert_eq!(
            body.matches("input_modes_on(").count(),
            3,
            "start-up, resume + fn"
        );
    }
}
