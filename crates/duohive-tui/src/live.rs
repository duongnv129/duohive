//! The agent pane's live stream (P2-D1, P2-D4, P2-D5, P2-D12): which agent is streamed,
//! when its stream opens and closes, the terminal its chunks draw on, and the frozen
//! scrollback snapshot.
//!
//! - One stream at a time. It opens [`SETTLE`] after the selection settles on a running
//!   agent, and closes (is dropped) when the selection moves or the pane is hidden. A move
//!   within the settle cancels the pending open.
//! - A size change resizes the window and, after the settle, opens the stream again: the
//!   view sends no fresh `Reset` on resize, and a shrinking `TermView` loses modes. While
//!   typing the re-open waits until typing ends, so keys stay on the opened stream.
//! - A stream that closes before any `Reset` means "not running": the summary stays, with
//!   no note. One that closes after a `Reset` ends Typing mode with `<agent>'s session
//!   ended`, as does the selected agent leaving running before its `Closed` arrives.
//!   Neither is opened again until the agent's status changes. A stream we let go of
//!   (pane hidden, reconnecting, selection moved) closes quietly, and opens again when it
//!   is wanted again.
//! - Nothing opens while the view isn't ready (still attaching); it is asked again every
//!   [`READY_POLL`].

use std::sync::Arc;
use std::time::Duration;

use duohive_core::command::Command;
use duohive_core::names::AgentName;
use duohive_core::ports::PaneView;
use duohive_core::status::Status;
use duohive_core::view::{
    DragStep, PaneChunk, PaneInput, PaneKey, PaneSize, PaneStream, StreamId, Wheel, X10_MAX,
};
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::focus::AgentMode;
use crate::input::mouse::WHEEL_LINES;
use crate::model::UiModel;
use crate::render::{LiveScreen, live_size};
use crate::term_view::{MouseMode, TermView};

/// How long the selection must rest before a stream opens (P2-D4).
pub(crate) const SETTLE: Duration = Duration::from_millis(100);
/// The most history `PgUp` asks for (P2-D12).
pub(crate) const SCROLLBACK_LINES: u16 = 2_000;
/// How often a view that is still attaching is asked whether it is ready.
const READY_POLL: Duration = Duration::from_millis(250);

/// An open stream.
pub(crate) struct Open {
    agent: AgentName,
    id: StreamId,
    rx: tokio::sync::mpsc::Receiver<PaneChunk>,
    size: PaneSize,
    /// A `Reset` has arrived for this agent's session (on this stream or the one it
    /// replaced after a resize).
    had_reset: bool,
}

/// An open waiting for the selection to settle.
struct Pending {
    agent: AgentName,
    size: PaneSize,
    at: Instant,
}

/// A frozen scrollback snapshot, drawn a window at a time.
struct Snapshot {
    term: TermView,
    top: u16,
}

/// The live stream and what it draws.
pub(crate) struct Live {
    view: Arc<dyn PaneView>,
    stream: Option<Open>,
    pending: Option<Pending>,
    /// The streamed agent's terminal, once a `Reset` has arrived.
    term: Option<TermView>,
    snapshot: Option<Snapshot>,
    scrollback: Option<oneshot::Receiver<Vec<u8>>>,
    /// The awaited history's first move up (a page, or a wheel tick), and the mode it
    /// was asked in: a mode change before it arrives drops it.
    scroll_asked: (u16, AgentMode),
    /// A stream for this agent closed while it had this status: not opened again until
    /// the status changes.
    blocked: Option<(AgentName, Status)>,
    /// The view wasn't ready: when to ask again.
    recheck: Option<Instant>,
    /// The size changed while typing: open the stream again once typing ends.
    reopen_deferred: bool,
    /// The agent the engine was last told you type into (P3-D19).
    typing_sent: Option<AgentName>,
    /// The encoding of the drag the CLI is being sent, from its press to its release.
    drag_sgr: Option<bool>,
    no_color: bool,
    /// DuoHive runs over SSH: a CLI would copy to the remote machine's clipboard, so drags
    /// stay DuoHive's.
    over_ssh: bool,
}

/// Why a stream is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Close {
    /// The stream closed itself: the window is gone, or was never there.
    Itself,
    /// We let go of it: the selection moved, the pane is hidden, or the app is
    /// reconnecting.
    Quiet,
}

impl Live {
    pub(crate) fn new(view: Arc<dyn PaneView>, no_color: bool, over_ssh: bool) -> Self {
        Self {
            view,
            stream: None,
            pending: None,
            term: None,
            snapshot: None,
            scrollback: None,
            scroll_asked: (0, AgentMode::Selected),
            blocked: None,
            recheck: None,
            reopen_deferred: false,
            typing_sent: None,
            drag_sgr: None,
            no_color,
            over_ssh,
        }
    }

    /// P3-D19: `Typing { agent: Some(..) }` when Typing mode starts on an agent, and
    /// `{ agent: None }` when it ends (`ctrl+q`, a click away, or the stream closing);
    /// `None` while nothing changed since the last one.
    pub(crate) fn typing_change(&mut self, m: &UiModel) -> Option<Command> {
        let now = m.typing().then(|| m.selected_agent().cloned()).flatten();
        if now == self.typing_sent {
            return None;
        }
        self.typing_sent.clone_from(&now);
        Some(Command::Typing { agent: now })
    }

    /// The agent and size the pane wants streamed now, if any; `None` also while the
    /// view isn't ready, the pane is hidden or the app is reconnecting.
    fn wanted(&mut self, m: &UiModel) -> Option<(AgentName, PaneSize)> {
        let empty = m.org.teams.is_empty() && m.org.roles.is_empty();
        if m.reconnecting > 0 || m.restoring.is_some() || empty || !self.view.ready() {
            return None;
        }
        let agent = m.selected_agent()?;
        let status = &m.view(agent).status;
        if let Some((a, s)) = &self.blocked {
            if a == agent && s == status {
                return None;
            }
            self.blocked = None;
        }
        if !status.state.is_running() {
            return None;
        }
        Some((agent.clone(), live_size(m)?))
    }

    /// Brings the stream in line with the model after any change: applies chunks already
    /// queued, closes a stream no longer wanted, schedules opens, and follows the pane's
    /// size. `true` when the screen changed.
    pub(crate) fn sync(&mut self, m: &mut UiModel, now: Instant) -> bool {
        m.drop_stale_typing_wanted();
        if !m.scrolled {
            self.snapshot = None;
        }
        let mut dirty = self.drain(m);
        // A view still attaching is asked again shortly; nothing else would wake us.
        self.recheck = (!self.view.ready()).then(|| now + READY_POLL);
        let want = self.wanted(m);
        if want.is_none() {
            // Nothing can open for the selected agent (blocked, reconnecting, not ready,
            // hidden), so a pending request would never complete: keys stay yours.
            m.drop_typing_wanted();
        }
        if let Some(open) = &self.stream
            && want.as_ref().map(|w| &w.0) != Some(&open.agent)
        {
            // Still selected but no longer running: its session ended, even when the
            // status arrived before the stream's `Closed`. Moved away, hidden or
            // reconnecting: close quietly.
            let stopped = m.selected_agent() == Some(&open.agent)
                && !m.view(&open.agent).status.state.is_running();
            let how = if stopped { Close::Itself } else { Close::Quiet };
            self.end(m, how);
            dirty = true;
        }
        match want {
            Some((agent, size)) => self.follow(agent, size, m, now),
            None => self.pending = None,
        }
        self.publish_live_agent(m);
        dirty
    }

    /// Schedules the open of `agent` at `size`, or follows a size change of its open
    /// stream: resized at once, and opened again after the settle for a fresh `Reset`;
    /// never while typing (P2-D1: keys stay on the stream that was opened), so the re-open
    /// waits until typing ends.
    fn follow(&mut self, agent: AgentName, size: PaneSize, m: &UiModel, now: Instant) {
        let typing = m.focus.agent_mode == AgentMode::Typing;
        let settle = |agent| Pending {
            agent,
            size,
            at: now + SETTLE,
        };
        let Some(open) = &mut self.stream else {
            match &mut self.pending {
                Some(p) if p.agent == agent => p.size = size,
                _ => self.pending = Some(settle(agent)),
            }
            return;
        };
        if open.size != size {
            let _ = self.view.resize(open.id, size);
            open.size = size;
            if let Some(term) = &mut self.term {
                term.resize(size);
            }
            self.reopen_deferred = true;
            self.pending = None;
        }
        if typing {
            // A re-open waits for typing to end.
            if self.pending.take().is_some() {
                self.reopen_deferred = true;
            }
        } else if self.reopen_deferred {
            self.reopen_deferred = false;
            self.pending = Some(settle(agent));
        } else if let Some(p) = &mut self.pending {
            p.size = size;
        }
    }

    /// When the loop must next call [`Self::open_due`]: the pending open, or the next
    /// readiness check.
    pub(crate) fn open_at(&self) -> Option<Instant> {
        let open = self.pending.as_ref().map(|p| p.at);
        [open, self.recheck].into_iter().flatten().min()
    }

    /// Opens the pending stream when it is due; a stream for the same agent is replaced,
    /// keeping its screen until the new `Reset`. Chunks the old stream already queued are
    /// applied first, so a `Closed` isn't lost (and a dead window isn't re-opened). `true`
    /// when the screen changed.
    pub(crate) fn open_due(&mut self, m: &mut UiModel, now: Instant) -> bool {
        self.recheck = None;
        if self.pending.as_ref().is_none_or(|p| p.at > now) {
            return false;
        }
        let had_stream = self.stream.is_some();
        let dirty = self.drain(m);
        let Some(p) = self.pending.take() else {
            return dirty;
        };
        if had_stream && self.stream.is_none() {
            return dirty;
        }
        let had_reset = match self.stream.take() {
            Some(old) => {
                // A snapshot or a history request belongs to the old stream.
                self.snapshot = None;
                self.scrollback = None;
                self.drag_sgr = None;
                m.scrolled = false;
                m.forget_terminal_press();
                old.agent == p.agent && old.had_reset
            }
            None => false,
        };
        match self.view.open(&p.agent, p.size) {
            Ok(PaneStream { id, rx }) => {
                let _ = self.view.resize(id, p.size);
                self.stream = Some(Open {
                    agent: p.agent,
                    id,
                    rx,
                    size: p.size,
                    had_reset,
                });
            }
            Err(_) => {
                self.term = None;
                let status = m.view(&p.agent).status.clone();
                if m.typing_wanted.as_ref() == Some(&p.agent) {
                    m.drop_typing_wanted();
                }
                self.blocked = Some((p.agent, status));
            }
        }
        self.publish_live_agent(m);
        dirty
    }

    /// Applies every chunk already queued on the stream; `true` when the screen changed.
    fn drain(&mut self, m: &mut UiModel) -> bool {
        let mut dirty = false;
        while let Some(open) = &mut self.stream {
            let chunk = match open.rx.try_recv() {
                Ok(chunk) => Some(chunk),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => None,
            };
            dirty |= self.on_chunk(chunk, m);
        }
        dirty
    }

    /// Whether a stream is open (its chunks are awaited).
    pub(crate) fn streaming(&self) -> bool {
        self.stream.is_some()
    }

    /// Whether a scrollback answer is awaited.
    pub(crate) fn scrolling_back(&self) -> bool {
        self.scrollback.is_some()
    }

    /// Applies a chunk (`None`: the stream's sender went away); `true` when the screen
    /// changed.
    pub(crate) fn on_chunk(&mut self, chunk: Option<PaneChunk>, m: &mut UiModel) -> bool {
        let Some(open) = &mut self.stream else {
            return false;
        };
        let changed = match chunk {
            Some(chunk @ PaneChunk::Reset { .. }) => {
                open.had_reset = true;
                let size = open.size;
                self.term
                    .get_or_insert_with(|| TermView::new(size))
                    .apply(&chunk);
                true
            }
            Some(chunk @ PaneChunk::Bytes(_)) => match &mut self.term {
                Some(term) if open.had_reset => {
                    term.apply(&chunk);
                    true
                }
                _ => false,
            },
            Some(PaneChunk::Closed { .. }) | None => {
                self.end(m, Close::Itself);
                true
            }
        };
        self.publish_live_agent(m);
        changed
    }

    /// Drops the stream and everything drawn from it; Typing mode ends. When the stream
    /// closed itself, a session that had shown its screen gets the footer note, and the
    /// agent isn't streamed again until its status changes.
    fn end(&mut self, m: &mut UiModel, how: Close) {
        let Some(open) = self.stream.take() else {
            return;
        };
        self.term = None;
        self.snapshot = None;
        self.scrollback = None;
        self.reopen_deferred = false;
        self.drag_sgr = None;
        m.scrolled = false;
        m.live_agent = None;
        m.forget_terminal_press();
        if m.typing_wanted.as_ref() == Some(&open.agent) {
            m.drop_typing_wanted();
        }
        if m.focus.agent_mode == AgentMode::Typing {
            m.focus.agent_mode = AgentMode::Selected;
        }
        if how == Close::Quiet {
            return;
        }
        if open.had_reset {
            m.footer_note = Some(format!("{}'s session ended", open.agent));
        }
        if m.selected_agent() == Some(&open.agent) {
            let status = m.view(&open.agent).status.clone();
            self.blocked = Some((open.agent, status));
        }
    }

    /// Tells the model which agent's terminal shows and whether its CLI takes drags, and
    /// starts the Typing a click or `enter` asked for once it is that agent's.
    fn publish_live_agent(&self, m: &mut UiModel) {
        m.live_agent = self.shown_agent().cloned();
        m.drag_reach = self.drag_reach();
        m.start_wanted_typing();
    }

    /// The last column and row a drag for the CLI can start on: X10 can't name a press past
    /// [`X10_MAX`]. `None` when drags are DuoHive's own.
    fn drag_reach(&self) -> Option<u16> {
        if self.over_ssh || self.snapshot.is_some() {
            return None;
        }
        self.shown_agent()?;
        match self.term.as_ref()?.mouse_mode() {
            MouseMode::On { sgr, drag: true } => Some(if sgr { u16::MAX } else { X10_MAX }),
            _ => None,
        }
    }

    /// The agent whose live terminal shows: its stream has delivered a `Reset`.
    fn shown_agent(&self) -> Option<&AgentName> {
        let open = self.stream.as_ref()?;
        (open.had_reset && self.term.is_some()).then_some(&open.agent)
    }

    /// Sends typed input to the open stream. A failure means the window is gone; its
    /// `Closed` follows.
    pub(crate) fn send(&self, input: PaneInput) {
        if let Some(open) = &self.stream {
            let _ = self.view.send(open.id, input);
        }
    }

    /// `PgUp` / `PgDn` (P2-D12): a page of the snapshot. With no snapshot, a CLI that
    /// took the mouse gets the key itself (P2-D25: its own view scrolls; a snapshot of a
    /// full-screen CLI holds no history), and otherwise `PgUp` asks for the history.
    pub(crate) fn scroll(&mut self, up: bool, m: &mut UiModel) {
        if self.snapshot.is_none() && self.wants_mouse().is_some() {
            let key = if up {
                PaneKey::PageUp
            } else {
                PaneKey::PageDown
            };
            self.send(PaneInput::Key(key));
            return;
        }
        let page = self.page();
        self.scroll_by(up, page, m);
    }

    /// One wheel tick over the agent pane at `col`, `row` (P2-D25): the snapshot moves
    /// [`WHEEL_LINES`]; with none, a CLI that took the mouse gets the tick, and otherwise
    /// a tick up asks for the history. Nothing for an agent not shown live.
    pub(crate) fn wheel(&mut self, up: bool, col: u16, row: u16, m: &mut UiModel) {
        if self.shown_agent().is_none() {
            return;
        }
        if self.snapshot.is_none()
            && let Some(sgr) = self.wants_mouse()
        {
            let wheel = if up { Wheel::Up } else { Wheel::Down };
            self.send(PaneInput::Mouse {
                wheel,
                col,
                row,
                sgr,
            });
            return;
        }
        self.scroll_by(up, WHEEL_LINES, m);
    }

    /// A left click on `agent`'s live terminal at `col`, `row`, for a CLI that took the
    /// mouse. Nothing while scrolled back, or once another agent is shown.
    pub(crate) fn click(&mut self, agent: &AgentName, col: u16, row: u16) {
        if self.shown_agent() != Some(agent) || self.snapshot.is_some() {
            return;
        }
        if let Some(sgr) = self.wants_mouse() {
            self.send(PaneInput::Click { col, row, sgr });
        }
    }

    /// One step of a drag on `agent`'s live terminal. A `Press` needs a CLI that takes drags
    /// now; the steps after it keep its encoding, and the release is sent even if the CLI
    /// has stopped reporting the mouse since.
    pub(crate) fn drag(&mut self, agent: &AgentName, step: DragStep, col: u16, row: u16) {
        if self.shown_agent() != Some(agent) {
            return;
        }
        if step == DragStep::Press {
            self.drag_sgr = self.drag_reach().and(self.wants_mouse());
        }
        let Some(sgr) = self.drag_sgr else { return };
        if step == DragStep::Move && self.wants_mouse().is_none() {
            return;
        }
        if step == DragStep::Release {
            self.drag_sgr = None;
        }
        self.send(PaneInput::Drag {
            step,
            col,
            row,
            sgr,
        });
    }

    /// `Some(sgr)` when the live terminal's program turned mouse reporting on.
    fn wants_mouse(&self) -> Option<bool> {
        match self.term.as_ref()?.mouse_mode() {
            MouseMode::On { sgr, .. } => Some(sgr),
            MouseMode::Off => None,
        }
    }

    /// Moves the snapshot `lines` up or down; down past the bottom returns to live. The
    /// first move up asks for the history, and makes that move once it arrives.
    fn scroll_by(&mut self, up: bool, lines: u16, m: &mut UiModel) {
        let page = self.page();
        match (&mut self.snapshot, up) {
            (Some(s), true) => s.top = s.top.saturating_sub(lines),
            (Some(s), false) => {
                let bottom = s.term.rows().saturating_sub(page);
                if s.top.saturating_add(lines) >= bottom {
                    self.snapshot = None;
                    m.scrolled = false;
                } else {
                    s.top += lines;
                }
            }
            (None, true) => {
                let Some(open) = &self.stream else {
                    return;
                };
                if open.had_reset && self.scrollback.is_none() {
                    self.scrollback = self.view.scrollback(open.id, SCROLLBACK_LINES).ok();
                    self.scroll_asked = (lines, m.focus.agent_mode);
                }
            }
            (None, false) => {}
        }
    }

    /// The history arrived: freeze it, moved up as asked (unless the mode changed
    /// meanwhile: typing started, or ended).
    pub(crate) fn on_scrollback(&mut self, bytes: Option<Vec<u8>>, m: &mut UiModel) -> bool {
        self.scrollback = None;
        let (Some(bytes), Some(open)) = (bytes, &self.stream) else {
            return false;
        };
        let (lines, mode) = self.scroll_asked;
        if m.focus.agent_mode != mode {
            return false;
        }
        let term = snapshot_term(&bytes, open.size.cols);
        let page = self.page();
        let bottom = term.rows().saturating_sub(page);
        self.snapshot = Some(Snapshot {
            term,
            top: bottom.saturating_sub(lines),
        });
        m.scrolled = true;
        true
    }

    /// Rows per page: the pane's.
    fn page(&self) -> u16 {
        self.stream.as_ref().map_or(1, |o| o.size.rows.max(1))
    }

    /// The stream and the scrollback request, borrowed apart so the loop can await
    /// both at once.
    pub(crate) fn waits(&mut self) -> (&mut Option<Open>, &mut Option<oneshot::Receiver<Vec<u8>>>) {
        (&mut self.stream, &mut self.scrollback)
    }

    /// What the agent pane draws: the snapshot when scrolled, else the live terminal
    /// once a `Reset` has arrived.
    pub(crate) fn screen(&self) -> Option<LiveScreen<'_>> {
        let open = self.stream.as_ref()?;
        let (term, first_row) = match &self.snapshot {
            Some(s) => (&s.term, s.top),
            None => (self.term.as_ref()?, 0),
        };
        Some(LiveScreen {
            agent: &open.agent,
            term,
            first_row,
            no_color: self.no_color,
        })
    }
}

/// The open stream's next chunk; never, without one.
pub(crate) async fn next_chunk(stream: &mut Option<Open>) -> Option<PaneChunk> {
    match stream {
        Some(open) => open.rx.recv().await,
        None => std::future::pending().await,
    }
}

/// The scrollback answer; `None` when the view dropped the request.
pub(crate) async fn next_scrollback(
    rx: &mut Option<oneshot::Receiver<Vec<u8>>>,
) -> Option<Vec<u8>> {
    match rx {
        Some(rx) => rx.await.ok(),
        None => std::future::pending().await,
    }
}

/// `capture-pane -p` output as a terminal as tall as its lines (`\n` ends each line).
fn snapshot_term(bytes: &[u8], cols: u16) -> TermView {
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let lines = body.iter().filter(|b| **b == b'\n').count() + 1;
    let rows = u16::try_from(lines).unwrap_or(u16::MAX);
    let mut fed = Vec::with_capacity(body.len() + lines);
    for &b in body {
        if b == b'\n' {
            fed.push(b'\r');
        }
        fed.push(b);
    }
    let mut term = TermView::new(PaneSize { cols, rows });
    term.apply(&PaneChunk::Bytes(fed));
    term
}

#[cfg(test)]
mod typing_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use duohive_core::org::NodeKey;
    use duohive_core::testkit::{FakePaneView, PaneCall, n};
    use ratatui::layout::Rect;

    use crate::fixtures::spec_model;

    /// auth-service (working) selected on a 120×36 screen, its stream open with a `Reset`.
    pub(super) fn opened() -> (Live, FakePaneView, UiModel, Instant) {
        let view = FakePaneView::default();
        let mut live = Live::new(Arc::new(view.clone()), false, false);
        let mut m = spec_model();
        m.selected = NodeKey::Agent(n("auth-service"));
        m.screen = Rect::new(0, 0, 120, 36);
        let t = Instant::now();
        live.sync(&mut m, t);
        live.open_due(&mut m, t + SETTLE);
        view.push(
            StreamId(1),
            PaneChunk::Reset {
                bytes: b"$ ".to_vec(),
                cursor: (2, 0),
            },
        );
        live.sync(&mut m, t + SETTLE);
        assert_eq!(m.live_agent, Some(n("auth-service")));
        (live, view, m, t + SETTLE)
    }

    #[test]
    fn a_closed_queued_before_a_reopen_is_not_lost() {
        let (mut live, view, mut m, t) = opened();
        m.screen = Rect::new(0, 0, 160, 48);
        live.sync(&mut m, t);
        // The window dies before the settle ends; its `Closed` is still queued.
        view.close(StreamId(1), "the window closed");
        live.open_due(&mut m, t + SETTLE);
        let opens = view
            .calls()
            .into_iter()
            .filter(|c| matches!(c, PaneCall::Open(..)))
            .count();
        assert_eq!(opens, 1, "no re-open of a dead window");
        assert_eq!(
            m.footer_note.as_deref(),
            Some("auth-service's session ended")
        );
        assert!(!live.streaming());
    }

    #[test]
    fn a_ready_null_view_leaves_nothing_armed() {
        let mut live = Live::new(Arc::new(duohive_core::ports::NoPaneView), false, false);
        let mut m = spec_model();
        m.selected = NodeKey::Agent(n("auth-service"));
        m.screen = Rect::new(0, 0, 120, 36);
        let t = Instant::now();
        live.sync(&mut m, t);
        live.open_due(&mut m, t + SETTLE);
        // The stream closes before any `Reset`: not running, no note, nothing to wake for.
        live.sync(&mut m, t + SETTLE);
        assert!(!live.streaming());
        assert_eq!(live.open_at(), None);
        assert_eq!(m.footer_note, None);
        live.sync(&mut m, t + SETTLE * 10);
        assert_eq!(live.open_at(), None);
    }

    #[test]
    fn a_replaced_stream_drops_its_scrollback() {
        let (mut live, _view, mut m, t) = opened();
        live.scroll(true, &mut m);
        assert!(live.scrolling_back());
        m.screen = Rect::new(0, 0, 160, 48);
        live.sync(&mut m, t);
        live.open_due(&mut m, t + SETTLE);
        assert!(!live.scrolling_back());
        assert!(!m.scrolled);
        assert!(live.snapshot.is_none());
    }

    #[test]
    fn snapshot_keeps_every_line() {
        let term = snapshot_term(b"one\ntwo\nthree\n", 10);
        assert_eq!(term.rows(), 3);
        let area = ratatui::layout::Rect::new(0, 0, 10, 2);
        let mut buf = ratatui::buffer::Buffer::empty(area);
        term.render_from(area, &mut buf, 1, false, true);
        let row = |y: u16| -> String { (0..10).map(|x| buf[(x, y)].symbol()).collect() };
        assert_eq!(row(0).trim_end(), "two");
        assert_eq!(row(1).trim_end(), "three");
    }
}
