//! Banners, the header line and the footer (UI §4.1, §4.12, D29).

use duohive_core::org::NodeKey;
use duohive_core::ports::OrgFileError;
use duohive_core::status::AgentState;
use duohive_core::time::Millis;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::form::{CHOOSER_HINT, HINT};
use super::{RenderCtx, fg, put};
use crate::focus::Pane;
use crate::format::{truncate_end, width, wrap_capped};
use crate::forms::{FieldKind, SettingsRow, SettingsState};
use crate::keymap::{ActionId, Keymap};
use crate::model::{DUO_LINE_MS, Dialog, SPACE_RETRY, UiModel};
use crate::theme::Palette;

/// Continuation lines of a banner start under its text, past ` ✕ `.
const BANNER_INDENT: &str = "   ";
const MAX_BANNER_LINES: usize = 3;

const AGENT_KEYS: &str = " enter type · z zoom · PgUp/PgDn scroll · space give work";
/// A stopped or errored agent has no terminal to type in or scroll; `enter` brings it up.
const AGENT_KEYS_STOPPED: &str = " enter start · z zoom · space give work";
/// A team or role's summary: no agent keys apply there.
const SUMMARY_KEYS: &str = " tab pane · esc back";
const SETTINGS_KEYS: &str = " ↑↓ move · space change · esc back";
const SETTINGS_STEP_KEYS: &str = " ↑↓ move · space change · ←→ step · esc back";
/// While a Settings text box is open.
const SETTINGS_EDIT_KEYS: &str = " enter save · esc cancel";
/// Typing's footer starts and ends with these (UI §4.1.2).
const TYPING_LEAD: &str = " TYPING · ";
const TYPING_TAIL: &str = " · ctrl+q stop typing";

/// The banner lines for each broken file, `org.toml` first, wrapped to `cells` after a ` · `
/// separator so the fix stays whole; continuation lines are indented under the text.
pub(super) fn banners(m: &UiModel, cells: usize) -> Vec<String> {
    let org = m.org_error.as_ref().map(|e| {
        let where_ = located("org.toml", e);
        format!(
            "✕ {where_}: {} · using your last good org · o open in $EDITOR",
            e.message
        )
    });
    let settings = m.settings_error.as_ref().map(|e| {
        let where_ = located("settings.toml", e);
        format!("✕ {where_}: {} · using default settings", e.message)
    });
    let room = cells.saturating_sub(BANNER_INDENT.len());
    org.into_iter()
        .chain(settings)
        .flat_map(|text| {
            wrap_capped(&text, room, MAX_BANNER_LINES)
                .into_iter()
                .enumerate()
                .map(|(i, line)| {
                    let lead = if i == 0 { " " } else { BANNER_INDENT };
                    format!("{lead}{line}")
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn located(file: &str, e: &OrgFileError) -> String {
    match e.line {
        Some(line) => format!("{file} line {line}"),
        None => file.to_owned(),
    }
}

/// Agents that are working and not quiet.
fn working_count(m: &UiModel) -> usize {
    m.agent_names()
        .into_iter()
        .map(|a| &m.view(a).status)
        .filter(|s| s.state == AgentState::Working && !s.quiet)
        .count()
}

/// The filter a click at column `x` of the header sets: the working count or the need-you
/// count (UI §4.1.1); finished is reached by `f` only.
pub(crate) fn count_at(m: &UiModel, compact: bool, x: u16) -> Option<crate::filter::Filter> {
    use crate::filter::Filter;
    let working = working_count(m);
    let need = m.needs_you.len();
    let agents = m.org.agents().len();
    let noun = if agents == 1 { "agent" } else { "agents" };
    let pieces: Vec<(String, Option<Filter>)> = if compact {
        vec![
            (" DuoHive".to_owned(), None),
            ("  ".to_owned(), None),
            (format!("● {working}"), Some(Filter::Working)),
            (" · ".to_owned(), None),
            (format!("◆ {need}"), Some(Filter::NeedYou)),
        ]
    } else {
        vec![
            (" DuoHive".to_owned(), None),
            (format!("   {agents} {noun}"), None),
            (" · ".to_owned(), None),
            (format!("● {working} working"), Some(Filter::Working)),
            (" · ".to_owned(), None),
            (format!("◆ {need} need you"), Some(Filter::NeedYou)),
        ]
    };
    let mut at = 0usize;
    for (text, filter) in pieces {
        let end = at + width(&text);
        if usize::from(x) >= at && usize::from(x) < end {
            return filter;
        }
        at = end;
    }
    None
}

/// ` DuoHive   6 agents · ● 2 working · ◆ 2 need you`, or ` DuoHive  ● 2 · ◆ 2` when compact.
pub(super) fn draw_header(buf: &mut Buffer, r: Rect, m: &UiModel, ctx: &RenderCtx, compact: bool) {
    let p = &ctx.palette;
    let working = working_count(m);
    let need = m.needs_you.len();
    let w = usize::from(r.width);
    let mut x = put(
        buf,
        r.x,
        r.y,
        " DuoHive",
        w,
        fg(p.fg).add_modifier(Modifier::BOLD),
    );
    let spans: Vec<(String, Style)> = if compact {
        vec![
            ("  ".to_owned(), fg(p.fg)),
            (format!("● {working}"), fg(p.working)),
            (" · ".to_owned(), fg(p.fg_muted)),
            (format!("◆ {need}"), fg(p.attention)),
        ]
    } else {
        let agents = m.org.agents().len();
        let noun = if agents == 1 { "agent" } else { "agents" };
        vec![
            (format!("   {agents} {noun}"), fg(p.fg)),
            (" · ".to_owned(), fg(p.fg_muted)),
            (format!("● {working} working"), fg(p.working)),
            (" · ".to_owned(), fg(p.fg_muted)),
            (format!("◆ {need} need you"), fg(p.attention)),
        ]
    };
    for (text, style) in spans {
        let room = w.saturating_sub(usize::from(x - r.x));
        x = put(buf, x, r.y, &text, room, style);
    }
    if let Some(chip) = m.filter.chip(compact) {
        let room = w.saturating_sub(usize::from(x - r.x));
        x = put(buf, x, r.y, &format!("   {chip}"), room, fg(p.attention));
    }
    if !m.typing() && m.dialog.is_none() {
        let help = format!(" · {} help", m.keymap.key(ActionId::KeyMap).label());
        let room = w.saturating_sub(usize::from(x - r.x));
        // Drop it whole rather than cut it mid-hint on a narrow header.
        if room >= width(&help) {
            put(buf, x, r.y, &help, room, fg(p.fg_muted));
        }
    }
}

/// The footer: Typing's footer (with any note) while typing, the note when one is set,
/// else the keys of the dialog or focused pane.
pub(super) fn draw_footer(
    buf: &mut Buffer,
    r: Rect,
    m: &UiModel,
    p: &Palette,
    (compact, now): (bool, Millis),
) {
    let text = match (&m.footer_note, &m.dialog) {
        (Some(_), None) if m.focus.pane == Pane::Agent && m.typing() => {
            return typing_footer(buf, r, m, p);
        }
        (Some(note), _) => format!(" {note}"),
        // A form is typing: its keys, never the tree's (`q` types there).
        (None, Some(Dialog::Form(f))) if f.editor.is_some() => {
            let hint = f.editor.as_ref().map_or("", super::prompt_editor::hint);
            format!(" {hint}")
        }
        (None, Some(Dialog::Form(f))) => {
            let prompt = f
                .fields
                .get(f.focus)
                .is_some_and(|x| x.kind == FieldKind::Prompt);
            // Added while a prompt field has focus.
            let newline = if prompt {
                format!(" · {} new line", m.new_line_label())
            } else {
                String::new()
            };
            format!(" {HINT}{newline}")
        }
        (None, Some(Dialog::Chooser(_))) => format!(" {CHOOSER_HINT}"),
        // The picker draws its own hint.
        (None, Some(Dialog::Resume(_))) => String::new(),
        (None, Some(Dialog::Worktrees(_))) =>
        // The list draws its own hint (UI §4.9); a note still shows.
        {
            String::new()
        }
        (None, Some(Dialog::GiveWork(g))) => format!(" {}", g.hint(&m.new_line_label())),
        (None, Some(Dialog::Confirm(c))) => confirm_keys(&c.yes_label),
        (None, Some(Dialog::Card(d))) => card_dialog_keys(m, d),
        (None, Some(Dialog::Settings(s))) => settings_keys(s).to_owned(),
        // Hidden, the chat's `→` action lines still show for a moment (UI §3).
        (None, None) if duo_line_at(m, now).is_some() => {
            format!(" {}", duo_line_at(m, now).unwrap_or_default())
        }
        (None, _) => match pane_keys(m, compact) {
            Some(keys) => keys_with_hint(m, &keys, usize::from(r.width)),
            None => return typing_footer(buf, r, m, p),
        },
    };
    let error = m.footer_note.is_some() && m.footer_note == m.error_note;
    let color = if error { p.error } else { p.fg_muted };
    put(buf, r.x, r.y, &text, usize::from(r.width), fg(color));
}

/// The keys of the focused pane; `None` while Typing, which draws its own footer.
fn pane_keys(m: &UiModel, compact: bool) -> Option<String> {
    Some(match m.focus.pane {
        Pane::Org if compact => org_keys_compact(&m.keymap, enter_hint(m)),
        Pane::Org => org_keys(&m.keymap, enter_hint(m)),
        Pane::NeedsYou => needs_you_keys(&m.keymap),
        Pane::Agent if m.typing() => return None,
        Pane::Agent => agent_keys(m),
        Pane::Chat => format!(" enter send · {} new line · tab pane", m.new_line_label()),
    })
}

/// Duo's latest action line, while it is under [`DUO_LINE_MS`] old and the chat is hidden.
fn duo_line_at(m: &UiModel, now: Millis) -> Option<String> {
    let (line, at) = m.duo_line.as_ref()?;
    (!m.settings.show_chat && now.0.saturating_sub(at.0) < DUO_LINE_MS).then(|| line.clone())
}

/// `keys` cut to leave room for the chat hint, which always ends the footer.
fn keys_with_hint(m: &UiModel, keys: &str, cells: usize) -> String {
    let hint = chat_hint(m);
    format!(
        "{}{hint}",
        truncate_end(keys, cells.saturating_sub(width(&hint)))
    )
}

/// The footer's last hint while the chat is hidden: `· c chat` (UI §3).
fn chat_hint(m: &UiModel) -> String {
    if m.settings.show_chat {
        return String::new();
    }
    format!(" · {} chat", m.keymap.key(ActionId::ToggleChat).label())
}

/// The footer columns of the `c chat` hint, when it is drawn and a click on it shows the chat.
pub(super) fn chat_hint_cols(m: &UiModel, compact: bool) -> Option<std::ops::Range<u16>> {
    if m.dialog.is_some() || m.footer_note.is_some() {
        return None;
    }
    let keys = pane_keys(m, compact)?;
    let hint = chat_hint(m);
    let cells = usize::from(m.screen.width);
    let shown = keys_with_hint(m, &keys, cells);
    let end = u16::try_from(width(&shown)).ok()?;
    // The leading ` · ` is not part of the target.
    let start = end.checked_sub(u16::try_from(width(&hint)).ok()?)? + 3;
    (!hint.is_empty()).then_some(start..end)
}

/// What `enter` does on the selected row, with its separator: `enter type` for an agent or
/// Duo that takes input (CT-D3, OCS-D4), `enter start` for a stopped or errored one (UI §4.13),
/// nothing on a team or a role.
fn enter_hint(m: &UiModel) -> &'static str {
    let agent = match &m.selected {
        NodeKey::Agent(a) => a,
        NodeKey::Duo => &m.org.duo.name,
        NodeKey::Team(_) | NodeKey::Role(_) => return "",
    };
    if m.view(agent).status.state.is_running() {
        "enter type · "
    } else {
        "enter start · "
    }
}

/// The org pane's keys (P2-D9), with `? help` (UI §4.11).
fn org_keys(km: &Keymap, enter: &str) -> String {
    let k = |a| km.key(a).label();
    format!(
        " tab pane · ↑↓ move · {}{} give work · {} stop · {} new · {} edit · {} zoom · {} help",
        enter,
        k(ActionId::GiveWork),
        k(ActionId::StartStop),
        k(ActionId::New),
        k(ActionId::Edit),
        k(ActionId::Zoom),
        k(ActionId::KeyMap),
    )
}

/// The org pane's keys in the compact layout (UI §4.1's compact mock).
fn org_keys_compact(km: &Keymap, enter: &str) -> String {
    format!(
        " tab pane · ↑↓ move · {}{} give work",
        enter,
        km.key(ActionId::GiveWork).label()
    )
}

/// The Needs you list's keys (UI §4.11).
fn needs_you_keys(km: &Keymap) -> String {
    format!(
        " ↑↓ move · enter go to agent · {} help",
        km.key(ActionId::KeyMap).label()
    )
}

/// The card dialog's keys (UI §4.6).
fn card_dialog_keys(m: &UiModel, d: &crate::card_dialog::CardDialog) -> String {
    let k = |a| m.keymap.key(a).label();
    let edit = if crate::card_dialog::focusable(m, d.card).contains(&ActionId::CardEdit) {
        format!(" · {} edit", k(ActionId::CardEdit))
    } else {
        String::new()
    };
    format!(
        " {} approve{edit} · {} reject · ←→ choose · enter press · esc close",
        k(ActionId::CardApprove),
        k(ActionId::CardReject)
    )
}

/// The agent pane's keys for what it shows: a running agent's terminal, a stopped or
/// errored agent's line (Duo included) or a team or role's summary.
fn agent_keys(m: &UiModel) -> String {
    match m.selected_agent() {
        Some(a) if m.view(a).status.state.is_running() => AGENT_KEYS.to_owned(),
        Some(_) => AGENT_KEYS_STOPPED.to_owned(),
        None => SUMMARY_KEYS.to_owned(),
    }
}

/// A confirmation's keys: `y` says yes, `n` or `esc` cancels, `tab` moves between the
/// buttons and `enter` presses the focused one (UI §4.8).
fn confirm_keys(yes_label: &str) -> String {
    let yes = yes_label.to_lowercase();
    format!(" y {yes} · n/esc cancel · tab switch · enter choose")
}

/// Settings' keys (UI §4.10); `←→` only on the controls that step.
fn settings_keys(s: &SettingsState) -> &'static str {
    match s.row {
        _ if s.editing.is_some() => SETTINGS_EDIT_KEYS,
        SettingsRow::Quiet | SettingsRow::Theme => SETTINGS_STEP_KEYS,
        _ => SETTINGS_KEYS,
    }
}

/// Typing mode's footer (UI §4.1.2). A note takes the middle, cut to keep both ends, and
/// loses its `space to try again`: `space` goes to the agent.
pub(super) fn typing_footer(buf: &mut Buffer, r: Rect, m: &UiModel, p: &Palette) {
    let w = usize::from(r.width);
    let middle = match &m.footer_note {
        Some(note) => {
            let note = note.strip_suffix(SPACE_RETRY).unwrap_or(note);
            let room = w.saturating_sub(width(TYPING_LEAD) + width(TYPING_TAIL));
            truncate_end(note, room)
        }
        None => {
            let agent = m
                .selected_agent()
                .map(ToString::to_string)
                .unwrap_or_default();
            format!("every key goes to {agent}, ctrl+c too")
        }
    };
    let text = format!("{TYPING_LEAD}{middle}{TYPING_TAIL}");
    put(buf, r.x, r.y, &text, w, fg(p.attention));
}
