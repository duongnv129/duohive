//! Keys to actions, and actions to model changes and effects (UI §4.8, §4.11, D8, D16).

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use duohive_core::command::{Command, OrgEdit};
use duohive_core::names::AgentName;
use duohive_core::org::{NodeKey, Org, Role, RoleKey};
use duohive_core::status::AgentState;
use duohive_core::usage::Feature;
use duohive_core::view::{DragStep, PaneInput};

pub(crate) use drag::drop_valid;
pub use drag::{Drag, DropTarget};
pub use menu::{Menu, MenuRow};
pub use select::TextSel;
pub(crate) use select::{paint as paint_selection, text as selected_text};

use crate::chat::{chat_action, chat_key};
use crate::first_run::FirstRun;
use crate::focus::Pane;
use crate::format::{age_of, format_age, status_word};
use crate::forms::{Chooser, Form, FormOutcome, FormPurpose};
use crate::keymap::{ActionId, Context, Keymap};
use crate::model::{Confirm, Dialog, UiModel};
use crate::tree::tree_rows;

const GROUP_STOP: &str = "s stops an agent";
const DUO_NOT_DELETABLE: &str = "Duo can't be deleted";
/// Added to the stop question when the agent is in a worktree (UI §4.8).
const STOP_KEEPS_WORKTREE: &str = "The worktree and its branch are kept.";
/// Ends the delete-role and delete-team questions (UI §4.8).
const WORKTREES_KEPT: &str = "Worktrees are kept and stay listed under w.";
/// The engine refuses every edit while `org.toml` doesn't parse (Review Focus 2).
const ORG_FILE_BROKEN: &str = "org.toml has an error · fix it first (o)";

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Select the node above.
    Up,
    /// Select the node below.
    Down,
    /// Start a stopped agent, stop an errored one, or ask before stopping a running one.
    StartStop,
    /// New here…: the chooser.
    New,
    /// Edit the selection; on Duo, Edit org.
    Edit,
    /// Delete the selection, asking first.
    Delete,
    /// Last reply on / off.
    ToggleReplies,
    /// Open `org.toml` in `$EDITOR`, then reload it.
    OpenOrgFile,
    /// Quit; agents keep running.
    Quit,
    /// `y` in a dialog.
    DialogYes,
    /// `n` in a dialog.
    DialogNo,
    /// `enter` in a dialog: act on the focused button.
    DialogEnter,
    /// Back one level; never quits.
    Esc,
    /// Next button or field.
    Tab,
    /// Previous button or field.
    BackTab,
    /// A typed character, in a form.
    Char(char),
    /// ← in a form: cursor left, or the previous choice.
    Left,
    /// → in a form: cursor right, or the next choice.
    Right,
    /// Cursor to the start of the word before it.
    WordLeft,
    /// Cursor to the end of the word after it.
    WordRight,
    /// Cursor to the start.
    Home,
    /// Cursor to the end.
    End,
    /// Delete before the cursor.
    Backspace,
    /// Delete under the cursor.
    DeleteForward,
    /// `ctrl+s`: save the form.
    Save,
    /// The new-line key: a newline in a prompt field or the chat input.
    NewLine,
    /// `enter` in a pane: act on the selection, or send the chat.
    Enter,
    /// `c`: show or hide the chat pane.
    ToggleChat,
    /// `ctrl+↑`: a taller chat.
    ChatGrow,
    /// `ctrl+↓`: a shorter chat.
    ChatShrink,
    /// `PgUp` in the agent pane: scroll back.
    PageUp,
    /// `PgDn` in the agent pane: scroll forward, and past the bottom back to live.
    PageDown,
    /// A key typed in Typing mode, for the agent.
    Type(KeyEvent),
    /// `ctrl+q` in Typing mode.
    StopTyping,
    /// `z`: zoom the selected agent, or restore.
    Zoom,
    /// `space`: Give work to the selected agent.
    GiveWork,
    /// `w`: the worktree list.
    Worktrees,
    /// `,`: Settings.
    Settings,
    /// `?`: the key map (UI §4.11).
    KeyMap,
    /// `f`: filter the tree by state (UI §4.1.4).
    Filter,
    /// `m`: move the selection (UI §4.8).
    Move,
    /// `r`: resume an old session (UI §4.13).
    Resume,
    /// `y` on a focused card.
    CardApprove,
    /// `e` on a focused card.
    CardEdit,
    /// `n` on a focused card.
    CardReject,
    /// The key a binding capture took (UI §4.10).
    Capture(KeyEvent),
}

/// What the app loop does after an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiEffect {
    /// Send a command to the core.
    Send(Command),
    /// Leave the app.
    Quit,
    /// Hand the terminal to `$EDITOR` on this file, then reload the org.
    OpenEditor(PathBuf),
    /// Send input to the live stream the agent pane shows.
    Pane(PaneInput),
    /// Copy the selected text (UI §5): the loop reads it from the frame it just drew.
    CopySelection,
    /// Scroll the agent pane's scrollback (P2-D12).
    Scroll {
        /// `PgUp`; else `PgDn`.
        up: bool,
    },
    /// One wheel tick over the agent pane (P2-D25): to the agent if its CLI took the
    /// mouse, else DuoHive's snapshot. `col` and `row` are 1-based in the live terminal.
    Wheel {
        /// Up; else down.
        up: bool,
        /// The pointer's column.
        col: u16,
        /// The pointer's row.
        row: u16,
    },
    /// A left click on an agent's live terminal, for its CLI if that took the mouse; the
    /// cell is 1-based as for [`UiEffect::Wheel`].
    Click {
        /// The agent clicked; nothing is sent if another is shown by then.
        agent: AgentName,
        /// The pointer's column.
        col: u16,
        /// The pointer's row.
        row: u16,
    },
    /// One step of a drag on an agent's live terminal, for its CLI; the cell is 1-based as
    /// for [`UiEffect::Wheel`].
    Drag {
        /// The agent the drag started on.
        agent: AgentName,
        /// What the button or the pointer did.
        step: DragStep,
        /// The pointer's column.
        col: u16,
        /// The pointer's row.
        row: u16,
    },
}

/// The action for a key press, given what has focus; `None` for keys with no meaning here.
///
/// A form is typing (UI §4.11): `q` types, and `ctrl+c` does nothing there, so a stray
/// `ctrl+c` never throws a draft away; `esc` cancels the form first.
pub fn map_key(m: &UiModel, k: KeyEvent) -> Option<Action> {
    if k.kind == KeyEventKind::Release {
        return None;
    }
    let k = control_forms::plain(m, k);
    // An open right-click menu takes the keys first.
    if m.menu.is_some() {
        return Some(menu::map_key(k));
    }
    // The wizard owns every key while it is up, so its fields can type `q` (UI §4.3);
    // a confirmation over it takes its own keys first.
    if let Some(w) = &m.wizard
        && !matches!(m.dialog, Some(Dialog::Confirm(_)))
    {
        return wizard_key(m, w, k);
    }
    if m.typing() {
        // Both CLIs read `ctrl+j` as a new line, whatever the terminal makes of `shift+enter`.
        let k = if m.keymap.is_new_line(&k) {
            KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL)
        } else {
            k
        };
        return Some(agent::typing_key(k));
    }
    // The card dialog reads its own bindings first, modified ones (`ctrl+y`) included.
    if matches!(m.dialog, Some(Dialog::Card(_))) {
        return crate::card_dialog::map_key(m, k);
    }
    if let Some(d @ (Dialog::Form(_) | Dialog::GiveWork(_))) = &m.dialog {
        return writing_key(m, d, k);
    }
    if matches!(&m.dialog, Some(Dialog::Settings(s)) if s.editing.is_some()) {
        return form_key(k);
    }
    if matches!(&m.dialog, Some(Dialog::Keys(s)) if s.capturing) {
        return Some(Action::Capture(k));
    }
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    if m.dialog.is_none() {
        match (ctrl, k.code) {
            (true, KeyCode::Up) => return Some(Action::ChatGrow),
            (true, KeyCode::Down) => return Some(Action::ChatShrink),
            _ => {}
        }
        // The chat input always takes typed text (UI §5).
        if m.focus.pane == Pane::Chat {
            if m.keymap.is_new_line(&k) {
                return Some(Action::NewLine);
            }
            return chat_key(k);
        }
    }
    if ctrl && k.code == KeyCode::Char('c') {
        return Some(Action::Quit);
    }
    // A binding with `ctrl` or `alt` (UI §4.10) reaches its action from a pane; no dialog
    // takes modified keys other than the card dialog's, which read them above.
    if ctrl || k.modifiers.contains(KeyModifiers::ALT) {
        return match &m.dialog {
            None => panes::pane_key(&m.keymap, m.focus.pane, &k),
            Some(_) => None,
        };
    }
    // The picker's search box takes every printable key, `q` included.
    if matches!(m.dialog, Some(Dialog::Resume(_))) {
        return resume::map_key(k);
    }
    let common = match k.code {
        KeyCode::Esc => Some(Action::Esc),
        KeyCode::Tab => Some(Action::Tab),
        KeyCode::BackTab => Some(Action::BackTab),
        KeyCode::Char('q') => Some(Action::Quit),
        _ => None,
    };
    if common.is_some() {
        return common;
    }
    match &m.dialog {
        Some(d) => dialog_key(d, k),
        None => panes::pane_key(&m.keymap, m.focus.pane, &k),
    }
}

/// Keys in the first-run wizard, or in its Role prompt.
fn wizard_key(m: &UiModel, w: &FirstRun, k: KeyEvent) -> Option<Action> {
    if !w.on_role_prompt() {
        return crate::first_run::map_key(k);
    }
    if m.keymap.is_new_line(&k) {
        return Some(Action::NewLine);
    }
    editor_key(k)
}

/// Keys in a form or in Give work, whose fields take typed text.
fn writing_key(m: &UiModel, d: &Dialog, k: KeyEvent) -> Option<Action> {
    if m.keymap.is_new_line(&k) {
        return Some(Action::NewLine);
    }
    match d {
        Dialog::Form(f) if !f.on_prompt() => form_key(k),
        _ => editor_key(k),
    }
}

/// The keys of an open dialog (forms and Give work took theirs earlier).
fn dialog_key(d: &Dialog, k: KeyEvent) -> Option<Action> {
    match d {
        Dialog::Confirm(_) => match k.code {
            KeyCode::Char('y') => Some(Action::DialogYes),
            KeyCode::Char('n') => Some(Action::DialogNo),
            KeyCode::Enter => Some(Action::DialogEnter),
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::Left => Some(Action::Left),
            KeyCode::Right => Some(Action::Right),
            _ => None,
        },
        Dialog::Worktrees(_) => match k.code {
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::Char('d') => Some(Action::Delete),
            KeyCode::Enter => Some(Action::DialogEnter),
            _ => None,
        },
        Dialog::MoveTo(_) => match k.code {
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::Enter => Some(Action::DialogEnter),
            _ => None,
        },
        Dialog::Settings(_) => match k.code {
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::Left => Some(Action::Left),
            KeyCode::Right => Some(Action::Right),
            KeyCode::Enter | KeyCode::Char(' ') => Some(Action::DialogEnter),
            _ => None,
        },
        Dialog::Chooser(_) => match k.code {
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::Enter => Some(Action::DialogEnter),
            _ => None,
        },
        Dialog::KeyMap(_) => match k.code {
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::PageUp => Some(Action::PageUp),
            KeyCode::PageDown => Some(Action::PageDown),
            KeyCode::Char('?') => Some(Action::Esc),
            _ => None,
        },
        Dialog::Keys(_) => match k.code {
            KeyCode::Up => Some(Action::Up),
            KeyCode::Down => Some(Action::Down),
            KeyCode::PageUp => Some(Action::PageUp),
            KeyCode::PageDown => Some(Action::PageDown),
            KeyCode::Enter => Some(Action::DialogEnter),
            KeyCode::Backspace => Some(Action::Backspace),
            _ => None,
        },
        // Forms and Give work took their keys above, before `common`.
        Dialog::Form(_) | Dialog::GiveWork(_) | Dialog::Resume(_) | Dialog::Card(_) => None,
    }
}

/// The action a bound key asks for in `context`.
fn bind_action(km: &Keymap, context: Context, k: KeyEvent) -> Option<Action> {
    km.action_for(context, &k).map(mapped)
}

/// The action a bound id names.
fn mapped(id: ActionId) -> Action {
    match id {
        ActionId::GiveWork => Action::GiveWork,
        ActionId::StartStop => Action::StartStop,
        ActionId::Resume => Action::Resume,
        ActionId::New => Action::New,
        ActionId::Edit => Action::Edit,
        ActionId::Move => Action::Move,
        ActionId::Delete => Action::Delete,
        ActionId::Zoom => Action::Zoom,
        ActionId::LastReply => Action::ToggleReplies,
        ActionId::OpenOrg => Action::OpenOrgFile,
        ActionId::Settings => Action::Settings,
        ActionId::Worktrees => Action::Worktrees,
        ActionId::Filter => Action::Filter,
        ActionId::KeyMap => Action::KeyMap,
        ActionId::ToggleChat => Action::ToggleChat,
        ActionId::CardApprove => Action::CardApprove,
        ActionId::CardEdit => Action::CardEdit,
        ActionId::CardReject => Action::CardReject,
        ActionId::NewLine => Action::NewLine,
    }
}

/// Keys in a text box: a form's, and moves by word and by screen.
pub(super) fn editor_key(k: KeyEvent) -> Option<Action> {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    match k.code {
        KeyCode::Left if ctrl || alt => Some(Action::WordLeft),
        KeyCode::Right if ctrl || alt => Some(Action::WordRight),
        KeyCode::Char('b') if alt => Some(Action::WordLeft),
        KeyCode::Char('f') if alt => Some(Action::WordRight),
        KeyCode::PageUp => Some(Action::PageUp),
        KeyCode::PageDown => Some(Action::PageDown),
        _ => form_key(k),
    }
}

/// Keys in a form: editing keys, and `ctrl+s` saves. The new-line key is read before these.
fn form_key(k: KeyEvent) -> Option<Action> {
    if k.modifiers.contains(KeyModifiers::CONTROL) {
        return (k.code == KeyCode::Char('s')).then_some(Action::Save);
    }
    if k.modifiers.contains(KeyModifiers::ALT) {
        return (k.code == KeyCode::Enter).then_some(Action::NewLine);
    }
    Some(match k.code {
        KeyCode::Esc => Action::Esc,
        KeyCode::Tab => Action::Tab,
        KeyCode::BackTab => Action::BackTab,
        KeyCode::Up => Action::Up,
        KeyCode::Down => Action::Down,
        KeyCode::Enter => Action::DialogEnter,
        KeyCode::Left => Action::Left,
        KeyCode::Right => Action::Right,
        KeyCode::Home => Action::Home,
        KeyCode::End => Action::End,
        KeyCode::Backspace => Action::Backspace,
        KeyCode::Delete => Action::DeleteForward,
        KeyCode::Char(c) => Action::Char(c),
        _ => return None,
    })
}

/// One key event: the action it maps to, or the unmapped-key path. The app loop calls
/// this and nothing else for a key, so the loop's dispatch is the tested one.
pub fn handle_key(m: &mut UiModel, k: KeyEvent) -> Vec<UiEffect> {
    match map_key(m, k) {
        Some(a) => update(m, a),
        None => {
            unmapped_key(m, k);
            Vec::new()
        }
    }
}

/// A key that maps to no action (the app loop's `None` from [`map_key`]): clears the click
/// and the footer note. While a typing request is pending (CT-D6) the note stays, and an
/// arrow, `esc` or `tab` cancels it; the agent pane maps neither `←` nor `→`, so they
/// arrive here.
pub fn unmapped_key(m: &mut UiModel, k: KeyEvent) {
    m.click = None;
    if m.typing_wanted.is_none() {
        m.footer_note = None;
    } else if k.kind != KeyEventKind::Release
        && matches!(
            k.code,
            KeyCode::Left
                | KeyCode::Right
                | KeyCode::Up
                | KeyCode::Down
                | KeyCode::Esc
                | KeyCode::Tab
                | KeyCode::BackTab
        )
    {
        m.drop_typing_wanted();
    }
}

/// Applies an action to the model; pure. Any key clears the footer note. A card keeps
/// focus only while the chat has it.
pub fn update(m: &mut UiModel, a: Action) -> Vec<UiEffect> {
    m.click = None;
    m.selection = None;
    if m.typing_wanted.is_some() && m.focus.agent_mode != crate::focus::AgentMode::Typing {
        // CT-D6: until the agent's terminal is live, DuoHive's own keys are ignored (not
        // buffered), so a fast typist cannot give work or zoom by accident; these cancel.
        match a {
            Action::Esc
            | Action::Tab
            | Action::BackTab
            | Action::Up
            | Action::Down
            | Action::Left
            | Action::Right => m.drop_typing_wanted(),
            _ => return Vec::new(),
        }
    }
    let feature = counted(m, &a);
    let filter = m.filter;
    let out = apply(m, a);
    // Counted only when it did something: a dialog opened, a command went out, the filter moved.
    if let Some(f) = feature
        && (m.dialog.is_some() || !out.is_empty() || m.filter != filter)
    {
        m.outbox.push(Command::Count(f));
    }
    out
}

/// The feature an action on the main screen uses, for the usage counters (TD §5.8): the
/// action, not the key, so a rebound key and a click count alike. Nothing is counted
/// inside a dialog, a menu or the wizard.
fn counted(m: &UiModel, a: &Action) -> Option<Feature> {
    if m.dialog.is_some() || m.menu.is_some() || m.wizard.is_some() {
        return None;
    }
    Some(match a {
        Action::Settings => Feature::ScreenSettings,
        Action::KeyMap => Feature::ScreenHelp,
        Action::OpenOrgFile => Feature::ScreenOrgEditor,
        Action::Filter => Feature::ActionFilter,
        Action::Move => Feature::ActionMoveAgent,
        Action::Resume => Feature::ActionResume,
        Action::GiveWork => Feature::ActionMessageAgent,
        Action::StartStop => Feature::ActionStop,
        // `enter` on a stopped or errored agent brings it up again.
        Action::Enter if m.focus.pane == Pane::Org && resume::brings_up(m) => {
            Feature::ActionRestart
        }
        _ => return None,
    })
}

/// The first-run wizard's keys (UI §4.3); Create org sends `Command::CreateOrg`, and
/// in replace mode a confirmation asks first (UI §4.8).
fn wizard_action(m: &mut UiModel, a: Action) -> Vec<UiEffect> {
    let Some(outcome) = m.wizard.as_mut().map(|w| {
        w.screen = m.screen;
        let outcome = crate::first_run::key(w, a, m.dirs.probe(), &m.home);
        (outcome, w.replace, w.template().name())
    }) else {
        return Vec::new();
    };
    let (outcome, replace, template) = outcome;
    match outcome {
        crate::first_run::Outcome::Continue => Vec::new(),
        crate::first_run::Outcome::Quit => vec![UiEffect::Quit],
        crate::first_run::Outcome::Cancel => {
            m.wizard = None;
            m.dialog = Some(Dialog::Settings(crate::forms::SettingsState {
                row: crate::forms::SettingsRow::Org,
                editing: None,
            }));
            Vec::new()
        }
        crate::first_run::Outcome::Create(command) if replace => {
            let count = m.org.agents().len();
            let confirm = Confirm {
                title: "Replace your org?".to_owned(),
                lines: vec![
                    format!(
                        "A new org from {template} replaces your teams, roles and agents \
                         ({count} agents). Duo and the org defaults are kept."
                    ),
                    "Running agents in it are stopped first.".to_owned(),
                    "Your current org.toml is kept as a backup.".to_owned(),
                ],
                yes_label: "Replace".to_owned(),
                focus_yes: false,
                on_yes: *command,
                back: None,
                back_list: None,
                back_resume: None,
            };
            m.dialog = Some(Dialog::Confirm(Box::new(confirm)));
            Vec::new()
        }
        crate::first_run::Outcome::Create(command) => vec![UiEffect::Send(*command)],
    }
}

fn apply(m: &mut UiModel, a: Action) -> Vec<UiEffect> {
    m.footer_note = None;
    // A refusal arrives before any further input; later ones aren't about the last send.
    m.give_sent = None;
    if a == Action::Quit {
        return vec![UiEffect::Quit];
    }
    if m.menu.is_some() {
        return menu::action(m, a);
    }
    if m.wizard.is_some() && !matches!(m.dialog, Some(Dialog::Confirm(_))) {
        return wizard_action(m, a);
    }
    match m.dialog.take() {
        Some(Dialog::Confirm(c)) => return confirm_action(m, c, a),
        Some(Dialog::Form(f)) => return form_action(m, f, a),
        Some(Dialog::Card(d)) => return crate::card_dialog::action(m, d, a),
        Some(Dialog::Chooser(c)) => {
            chooser_action(m, c, a);
            return Vec::new();
        }
        Some(Dialog::GiveWork(g)) => return give_work::action(m, g, a),
        Some(Dialog::Worktrees(l)) => return worktrees::action(m, l, a),
        Some(Dialog::MoveTo(p)) => return move_to::action(m, p, a),
        Some(Dialog::Resume(p)) => return resume::action(m, p, a),
        Some(Dialog::Settings(s)) => return settings::action(m, s, a),
        Some(Dialog::KeyMap(s)) => return keymap::map_action(m, s, a),
        Some(Dialog::Keys(s)) => return keymap::editor_action(m, s, a),
        None => {}
    }
    if m.zoomed_agent().is_some()
        && matches!(
            a,
            Action::Tab | Action::BackTab | Action::ChatGrow | Action::ChatShrink
        )
    {
        // The zoomed pane is the only pane.
        return Vec::new();
    }
    // `esc` layers (UI §4.7): the suggestion list closes first; `tab` takes from it.
    if m.focus.pane == Pane::Chat && m.suggest.is_some() && matches!(a, Action::Esc | Action::Tab) {
        return chat_action(m, a);
    }
    match a {
        Action::Esc if m.zoomed_agent().is_some() => {
            panes::restore_zoom(m);
            return Vec::new();
        }
        // In the org pane `esc` clears a filter; from another pane it goes back there first.
        Action::Esc if m.focus.pane == Pane::Org && crate::filter::clear(m) => {
            return Vec::new();
        }
        Action::Esc => {
            panes::back_to_org(m);
            return Vec::new();
        }
        Action::Worktrees => return worktrees::open(m),
        Action::Settings => return settings::open(m),
        Action::KeyMap => return keymap::open(m),
        Action::ToggleChat => return panes::toggle_chat(m),
        Action::Move => return move_to::open(m),
        Action::Filter => {
            crate::filter::cycle(m);
            return agent::view_if_finished(m);
        }
        Action::CardApprove | Action::CardEdit | Action::CardReject | Action::Capture(_) => {
            return Vec::new();
        }
        Action::Zoom => {
            panes::toggle_zoom(m);
            return agent::view_if_finished(m);
        }
        Action::Tab | Action::BackTab => {
            panes::move_focus(m, a == Action::Tab);
            return agent::view_if_finished(m);
        }
        Action::ChatGrow | Action::ChatShrink => {
            panes::resize_chat(m, a == Action::ChatGrow);
            return Vec::new();
        }
        _ => {}
    }
    match m.focus.pane {
        Pane::Org => org_action(m, a),
        Pane::NeedsYou => panes::needs_you_action(m, a),
        Pane::Agent => agent::agent_action(m, a),
        Pane::Chat => chat_action(m, a),
    }
}

/// An action in the org pane.
fn org_action(m: &mut UiModel, a: Action) -> Vec<UiEffect> {
    match a {
        Action::Up => select_next(m, false),
        Action::Down => select_next(m, true),
        Action::Left => {
            panes::fold(m);
            Vec::new()
        }
        Action::Right => {
            panes::unfold(m);
            Vec::new()
        }
        Action::Enter if resume::brings_up(m) => resume::start_or_resume(m),
        Action::Enter => {
            panes::enter(m);
            if m.focus.pane == Pane::Agent {
                agent::view_if_finished(m)
            } else {
                Vec::new()
            }
        }
        Action::StartStop => start_stop(m),
        Action::Resume => resume::start_or_resume(m),
        Action::Delete => delete(m),
        Action::New => new_here(m),
        Action::Edit => edit_here(m),
        Action::ToggleReplies => {
            m.settings.show_last_reply = !m.settings.show_last_reply;
            vec![UiEffect::Send(Command::UpdateSettings(m.settings.clone()))]
        }
        Action::OpenOrgFile => vec![UiEffect::OpenEditor(m.org_toml.clone())],
        Action::GiveWork => give_work::open(m),
        _ => Vec::new(),
    }
}

/// Pasted text goes to the agent while typing (as a bracketed paste), to the open form's
/// focused field, or to the focused chat input; elsewhere it is dropped.
pub fn paste(m: &mut UiModel, text: &str) -> Vec<UiEffect> {
    if let Some(w) = m.wizard.as_mut() {
        w.screen = m.screen;
        crate::first_run::paste(w, text);
        crate::first_run::refresh_suggest(w, m.dirs.probe(), &m.home);
        return Vec::new();
    }
    if m.typing() {
        // Scrolled back while typing: the paste returns to live, as any key (P2-D25).
        m.scrolled = false;
        return vec![UiEffect::Pane(PaneInput::Paste(text.to_owned()))];
    }
    match &mut m.dialog {
        Some(Dialog::Form(f)) => {
            f.screen = m.screen;
            f.paste(text, &m.org);
            f.probe_dir(&m.org, m.dirs.probe(), &m.home);
            f.refresh_suggest(m.dirs.probe(), &m.home);
        }
        Some(Dialog::GiveWork(g)) => {
            g.screen = m.screen;
            g.paste(text);
        }
        None if m.focus.pane == Pane::Chat => {
            m.chat_input.insert_str(text);
            crate::chat::refresh_suggest(m);
        }
        _ => {}
    }
    Vec::new()
}

/// `y`, `n`, `enter`, `esc` and `tab` in a confirmation; one a form asked goes back to it.
fn confirm_action(m: &mut UiModel, mut c: Box<Confirm>, a: Action) -> Vec<UiEffect> {
    let yes = match a {
        Action::DialogYes => true,
        Action::DialogEnter => c.focus_yes,
        Action::DialogNo | Action::Esc => false,
        Action::Tab
        | Action::BackTab
        | Action::Up
        | Action::Down
        | Action::Left
        | Action::Right => {
            c.focus_yes = !c.focus_yes;
            m.dialog = Some(Dialog::Confirm(c));
            return Vec::new();
        }
        _ => {
            m.dialog = Some(Dialog::Confirm(c));
            return Vec::new();
        }
    };
    if let Some(mut back) = c.back {
        back.saving = yes;
        m.dialog = Some(Dialog::Form(back));
    }
    if let Some(list) = c.back_list {
        m.dialog = Some(Dialog::Worktrees(list));
    }
    if let Some(mut picker) = c.back_resume
        && !yes
    {
        picker.confirm = None;
        m.dialog = Some(Dialog::Resume(picker));
    }
    if yes {
        vec![UiEffect::Send(c.on_yes)]
    } else {
        Vec::new()
    }
}

/// A key in a form: a save sends the edit and leaves the form waiting for the engine.
fn form_action(m: &mut UiModel, mut f: Box<Form>, a: Action) -> Vec<UiEffect> {
    f.sync_duo_state(m.view(&m.org.duo.name).status.state);
    f.screen = m.screen;
    let out = f.handle(a, &m.org);
    match out {
        FormOutcome::Continue => {
            f.probe_dir(&m.org, m.dirs.probe(), &m.home);
            f.refresh_suggest(m.dirs.probe(), &m.home);
            m.dialog = Some(Dialog::Form(f));
            Vec::new()
        }
        FormOutcome::Cancel => {
            // A card's form goes back to the card, unanswered (UI §4.6).
            if let FormPurpose::Card(id) = f.purpose {
                crate::card_dialog::open(m, id);
            }
            Vec::new()
        }
        FormOutcome::Edit(edit) => match f.purpose {
            FormPurpose::Card(id) => crate::card_dialog::approve_edited(m, id, edit),
            FormPurpose::Edit => {
                f.saving = true;
                m.dialog = Some(Dialog::Form(f));
                vec![UiEffect::Send(Command::EditOrg(edit))]
            }
        },
        FormOutcome::Confirm(c) => {
            let on_yes = match f.purpose {
                FormPurpose::Card(id) => crate::card_dialog::approve_command(m, id, c.on_yes),
                FormPurpose::Edit => c.on_yes,
            };
            let c = Confirm {
                back: Some(f),
                on_yes,
                ..c
            };
            m.dialog = Some(Dialog::Confirm(Box::new(c)));
            Vec::new()
        }
    }
}

/// `↑↓` (and `tab`) choose, `enter` opens the form, `esc` closes.
fn chooser_action(m: &mut UiModel, mut c: Chooser, a: Action) {
    match a {
        Action::Up | Action::BackTab => c.step(false),
        Action::Down | Action::Tab => c.step(true),
        Action::DialogEnter => {
            if let Some(f) = c.open(&m.org, m.dirs.probe(), &m.home) {
                m.open_form(f);
            }
            return;
        }
        Action::Esc | Action::DialogNo => return,
        _ => {}
    }
    m.dialog = Some(Dialog::Chooser(c));
}

/// `n`: the chooser for the selection.
fn new_here(m: &mut UiModel) -> Vec<UiEffect> {
    if m.org_error.is_some() {
        return note(m, ORG_FILE_BROKEN);
    }
    m.dialog = Some(Dialog::Chooser(Chooser::for_selection(&m.org, &m.selected)));
    Vec::new()
}

/// `e`: the selection's form; on Duo, Edit org.
fn edit_here(m: &mut UiModel) -> Vec<UiEffect> {
    if m.org_error.is_some() {
        return note(m, ORG_FILE_BROKEN);
    }
    let (dirs, home) = (m.dirs.probe(), m.home.as_path());
    let form = match &m.selected {
        NodeKey::Duo => Form::edit_org(&m.org, m.view(&m.org.duo.name)),
        NodeKey::Agent(a) if m.org.is_duo(a) => Form::edit_org(&m.org, m.view(a)),
        NodeKey::Agent(a) => {
            let has_worktrees = m.worktrees.iter().any(|r| &r.agent == a);
            Form::edit_agent(&m.org, a, m.view(a), has_worktrees, dirs, home)
        }
        NodeKey::Role(k) => Form::edit_role(&m.org, k, dirs, home),
        NodeKey::Team(t) => Form::edit_team(&m.org, t, dirs, home),
    };
    m.open_form(form);
    Vec::new()
}

/// Moves the selection to the next node row (detail lines are skipped); landing on a
/// finished agent marks it seen (UI §2.1).
fn select_next(m: &mut UiModel, down: bool) -> Vec<UiEffect> {
    let keys: Vec<NodeKey> = tree_rows(m, false, false, m.now)
        .into_iter()
        .filter_map(|r| r.key)
        .collect();
    let at = keys.iter().position(|k| k == &m.selected);
    let next = match (at, down) {
        (None, _) => Some(0),
        (Some(i), true) => (i + 1 < keys.len()).then_some(i + 1),
        (Some(i), false) => i.checked_sub(1),
    };
    let Some(key) = next.and_then(|i| keys.get(i)) else {
        return Vec::new();
    };
    m.selected = key.clone();
    match agent_of(m, key) {
        Some(a) if m.view(&a).status.state == AgentState::Finished => {
            vec![UiEffect::Send(Command::ViewAgent { agent: a })]
        }
        _ => Vec::new(),
    }
}

/// The agent a node names: Duo's name for Duo, `None` for teams and roles.
fn agent_of(m: &UiModel, key: &NodeKey) -> Option<AgentName> {
    match key {
        NodeKey::Duo => Some(m.org.duo.name.clone()),
        NodeKey::Agent(a) => Some(a.clone()),
        NodeKey::Team(_) | NodeKey::Role(_) => None,
    }
}

/// `s` only stops: errored → stop (D16); running → ask first (UI §4.8); stopped → a note that
/// says how to start (UI §4.11).
fn start_stop(m: &mut UiModel) -> Vec<UiEffect> {
    let Some(agent) = agent_of(m, &m.selected) else {
        m.footer_note = Some(GROUP_STOP.to_owned());
        return Vec::new();
    };
    let status = &m.view(&agent).status;
    match status.state {
        AgentState::Stopped => {
            m.footer_note = Some(resume::stopped_note(m));
            Vec::new()
        }
        AgentState::Errored => vec![UiEffect::Send(Command::StopAgent { agent })],
        _ => {
            let age = age_of(status, m.now)
                .map(|d| format!(" ({})", format_age(d)))
                .unwrap_or_default();
            let word = status_word(status);
            let line = if m.view(&agent).worktree.is_some() {
                format!("Stop {agent}? It is {word}{age} in a worktree. {STOP_KEEPS_WORKTREE}")
            } else {
                format!("Stop {agent}? It is {word}{age}.")
            };
            m.dialog = Some(confirm(
                "Stop agent?",
                vec![line],
                "Stop",
                Command::StopAgent { agent },
            ));
            Vec::new()
        }
    }
}

/// `d`: asks before deleting a stopped node; refuses with the reason in the footer otherwise.
fn delete(m: &mut UiModel) -> Vec<UiEffect> {
    let key = m.selected.clone();
    let (title, first, agents) = match &key {
        NodeKey::Duo => return note(m, DUO_NOT_DELETABLE),
        NodeKey::Agent(a) if m.org.is_duo(a) => return note(m, DUO_NOT_DELETABLE),
        NodeKey::Agent(a) => {
            let Some(loc) = m.org.find_agent(a) else {
                return Vec::new();
            };
            let role = NodeKey::Role(RoleKey {
                team: loc.team.map(|t| t.name.clone()),
                role: loc.role.name.clone(),
            });
            let first = format!("Delete agent {a} in {}?", m.org.breadcrumb(&role));
            ("Delete agent?", first, vec![a.clone()])
        }
        NodeKey::Role(k) => {
            let Some(role) = find_role(&m.org, k) else {
                return Vec::new();
            };
            let place = match &k.team {
                Some(t) => format!(" in {t}"),
                None => String::new(),
            };
            let first = format!("Delete role {}{place}?", k.role);
            ("Delete role?", first, names(std::slice::from_ref(role)))
        }
        NodeKey::Team(t) => {
            let Some(team) = m.org.teams.iter().find(|x| &x.name == t) else {
                return Vec::new();
            };
            (
                "Delete team?",
                format!("Delete team {t}?"),
                names(&team.roles),
            )
        }
    };
    if let Some(busy) = agents
        .iter()
        .find(|a| m.view(a).status.state != AgentState::Stopped)
    {
        return note(m, &format!("stop {busy} first"));
    }
    let lines = match &key {
        NodeKey::Agent(_) => vec![first],
        _ => {
            let mut lines = removes(m, &first, &agents);
            lines.push(WORKTREES_KEPT.to_owned());
            lines
        }
    };
    let on_yes = Command::EditOrg(OrgEdit::Delete(key));
    m.dialog = Some(confirm(title, lines, "Delete", on_yes));
    Vec::new()
}

/// `<first> It removes n agents:` and one indented line per agent (UI §4.8).
fn removes(m: &UiModel, first: &str, agents: &[AgentName]) -> Vec<String> {
    let head = match agents.len() {
        0 => format!("{first} It has no agents."),
        1 => format!("{first} It removes 1 agent:"),
        k => format!("{first} It removes {k} agents:"),
    };
    std::iter::once(head)
        .chain(
            agents
                .iter()
                .map(|a| format!("  {a} ({})", m.view(a).status.state.word())),
        )
        .collect()
}

fn names(roles: &[Role]) -> Vec<AgentName> {
    roles
        .iter()
        .flat_map(|r| r.agents.iter().map(|a| a.name.clone()))
        .collect()
}

pub(crate) fn find_role<'a>(org: &'a Org, k: &RoleKey) -> Option<&'a Role> {
    let roles = match &k.team {
        Some(t) => &org.teams.iter().find(|x| &x.name == t)?.roles,
        None => &org.roles,
    };
    roles.iter().find(|r| r.name == k.role)
}

fn note(m: &mut UiModel, text: &str) -> Vec<UiEffect> {
    m.footer_note = Some(text.to_owned());
    Vec::new()
}

/// A confirmation that opens with focus on Cancel.
fn confirm(title: &str, lines: Vec<String>, yes: &str, on_yes: Command) -> Dialog {
    Dialog::Confirm(Box::new(Confirm {
        title: title.to_owned(),
        lines,
        yes_label: yes.to_owned(),
        focus_yes: false,
        on_yes,
        back: None,
        back_list: None,
        back_resume: None,
    }))
}

mod agent;
mod control_forms;
mod drag;
pub(crate) mod give_work;
mod keymap;
mod menu;
pub(crate) mod mouse;
mod move_to;
mod panes;
pub(crate) mod resume;
mod select;
mod settings;
mod worktrees;

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod bring_up_tests;
#[cfg(test)]
mod chat_tests;
#[cfg(test)]
mod chat_toggle_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod keymap_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
pub(super) mod mouse_tests;
#[cfg(test)]
mod move_tests;
#[cfg(test)]
mod resume_tests;
#[cfg(test)]
pub(crate) use move_tests::spec_org as spec_move_org;
#[cfg(test)]
pub(crate) use move_tests::spec_org as move_spec_org;
#[cfg(test)]
pub(crate) fn open_menu_for(m: &mut UiModel, node: NodeKey, at: ratatui::layout::Position) {
    m.menu = Some(menu::build(m, node, at));
}
#[cfg(test)]
mod pane_tests;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
mod settings_learn_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod worktree_tests;
#[cfg(test)]
mod zoom_tests;
