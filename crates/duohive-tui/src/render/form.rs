//! Forms and the New chooser over the main screen (UI §4.4.1–4.4.2).

use duohive_core::colour::TeamColour;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Style};

use super::button_row::{self, Button};
use super::form_layout::{PromptBox, Row, layout};
use super::text_box::{self, TextBox};
use super::{LIGHT, draw_box, fg, put};
use crate::dir_suggest::DirSuggest;
use crate::format::{one_line, pad_right, truncate_end, width};
use crate::forms::{Chooser, Field, FieldId, FieldKind, Form, VISIBLE_ROWS};
use crate::input::Action;
use crate::theme::Palette;

const MARGIN: u16 = 4;
/// The width the forms' fields are laid out for.
const FORM_BASE: u16 = 80;
/// The widest a form gets: lines of text stay readable.
const FORM_MAX: u16 = 120;
/// Cells after a form's buttons, as the mock-ups leave them.
const BUTTONS_MARGIN: u16 = 8;
/// Headings, footers and stacked prompts start this far in.
pub(super) const TEXT_X: u16 = 2;
/// Cells between a control and the next one on its line.
const ROW_GAP: u16 = 3;
pub(super) const FOCUS: &str = "▌";
const HINT: &str = "tab next field · ctrl+s save · esc cancel";
/// The same with the cursor in a prompt; the footer adds `esc cancel`.
const PROMPT_HINT: &str = "enter new line · tab next field · ctrl+s save";
/// The same with a select focused; the footer adds `esc cancel`.
const SELECT_HINT: &str = "←→ change · enter list · ctrl+s save";
const CHOOSER_WIDTH: u16 = 40;
pub(super) const CHOOSER_HINT: &str = "↑↓ choose · enter open form · esc";
const INHERIT: &str = "inherit: ";
const LIST_HINT: &str = "↑↓ · enter choose · esc close";
const POPUP_HINT: &str = "type to filter · ↑↓ · enter choose · esc close";
/// The hint under a Directory field's folder popup.
const SUGGEST_HINT: &str = "↑↓ · enter pick · tab into · esc close";
/// After a git repository's name in the folder popup.
const GIT_TAIL: &str = "   git";
/// After a value that can't be chosen: worktrees `on` where there is no repository.
const NEEDS_REPO: &str = "   needs a git repo";
/// The popup is at least this wide inside its border.
const POPUP_MIN: usize = 24;

/// The box: centred, at most the form's width, as tall as its rows (clipped to the screen).
pub(super) fn frame_box(
    buf: &mut Buffer,
    area: Rect,
    w: u16,
    rows: usize,
    title: &str,
    p: &Palette,
) -> Rect {
    let r = centred(area, w, rows);
    panel(buf, r, title, p);
    r
}

/// How wide a form is on `screen` (UI §4.4.1). It depends on nothing else, so typing never
/// changes it.
pub(super) fn form_width(screen: Rect) -> u16 {
    screen.width.saturating_sub(MARGIN).min(FORM_MAX)
}

/// Where a box this wide with `rows` rows inside goes on `area`.
pub(super) fn centred(area: Rect, w: u16, rows: usize) -> Rect {
    let w = w.min(area.width.saturating_sub(MARGIN));
    let h = u16::try_from(rows)
        .unwrap_or(u16::MAX)
        .saturating_add(2)
        .min(area.height);
    Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

/// A dialog's empty frame at `r`, over whatever was there.
pub(super) fn panel(buf: &mut Buffer, r: Rect, title: &str, p: &Palette) {
    let inside = Style::default().fg(p.fg).bg(p.bg_panel);
    let w = usize::from(r.width);
    for y in r.y..r.bottom() {
        put(buf, r.x, y, &" ".repeat(w), w, inside);
    }
    draw_box(buf, r, title, &LIGHT, fg(p.border_focus), inside);
}

/// Draws a form; returns where the terminal cursor goes (the focused text field).
pub(super) fn draw_form(buf: &mut Buffer, area: Rect, f: &Form, p: &Palette) -> Option<Position> {
    let layout = layout(area, f, p);
    let r = layout.frame;
    panel(buf, r, &f.title, p);
    let x0 = r.x + 1;
    let right = r.right().saturating_sub(1);
    let mut cursor = None;
    let mut popup: Option<(u16, u16, &Field)> = None;
    for (row, y) in layout.shown() {
        let line = Line { x0, y, right };
        match row {
            // The box is drawn whole, below.
            Row::Blank | Row::Prompt => {}
            Row::Text(x, text, color) => {
                line.put(x0 + x, text, fg(*color), buf);
            }
            Row::Stacked(level, prompt, level_w) => {
                draw_stacked(buf, line, level, *prompt, *level_w, p);
            }
            Row::Fields(group) => {
                if let Some(c) = draw_fields(buf, line, f, group, p, &mut popup) {
                    cursor = Some(c);
                }
            }
            Row::Buttons if f.asking => {
                let at = Position::new(x0 + TEXT_X, y);
                text_box::draw_question(buf, at, usize::from(right.saturating_sub(at.x)), p);
            }
            Row::Buttons => draw_buttons(buf, line, f, p),
        }
    }
    if let Some(b) = &layout.prompt
        && let Some(at) = draw_prompt(buf, b, f, p)
    {
        cursor = Some(at);
    }
    if let Some((x, y, fld)) = popup {
        draw_popup(buf, area, (x, y), fld, right, p);
    }
    cursor.filter(|at| !f.asking && r.contains(*at))
}

/// The prompt's box; a click on it anywhere but on the text moves focus there.
fn draw_prompt(buf: &mut Buffer, b: &PromptBox, f: &Form, p: &Palette) -> Option<Position> {
    let fld = f.fields.get(b.field)?;
    if !f.asking {
        let keys = after_popup(f, vec![Action::Tab; f.tabs_to(b.field)]);
        super::hits::record(b.part.cells, keys);
    }
    let shown = TextBox {
        title: &fld.label,
        editor: &fld.editor,
        focused: f.focus == b.field,
    };
    text_box::draw(buf, b.part, &shown, p)
}

/// Where a row goes: its first inner cell, its line and the border's column.
#[derive(Clone, Copy)]
pub(super) struct Line {
    pub(super) x0: u16,
    pub(super) y: u16,
    pub(super) right: u16,
}

impl Line {
    /// Writes `s` at `x`, never past the border; returns the next x.
    pub(super) fn put(self, x: u16, s: &str, style: Style, buf: &mut Buffer) -> u16 {
        let room = usize::from(self.right.saturating_sub(x));
        if room == 0 {
            return x;
        }
        put(buf, x, self.y, s, room, style)
    }
}

/// `┊ Payments  (none)`: one level the agent's prompt stacks under, read-only.
fn draw_stacked(
    buf: &mut Buffer,
    line: Line,
    level: &str,
    prompt: Option<&str>,
    level_w: usize,
    p: &Palette,
) {
    let x = line.put(line.x0 + TEXT_X, "┊ ", fg(p.fg_muted), buf);
    let x = line.put(x, &pad_right(level, level_w + 2), fg(p.fg_muted), buf);
    let room = usize::from(line.right.saturating_sub(x));
    let text = match prompt {
        Some(t) => truncate_end(&one_line(t), room),
        None => "(none)".to_owned(),
    };
    line.put(x, &text, fg(p.fg_muted), buf);
}

/// A line of fields: label, control, suffix; returns the cursor when one is focused.
fn draw_fields<'a>(
    buf: &mut Buffer,
    line: Line,
    f: &'a Form,
    group: &[usize],
    p: &Palette,
    popup: &mut Option<(u16, u16, &'a Field)>,
) -> Option<Position> {
    let mut x = line.x0;
    let mut cursor = None;
    for (k, &i) in group.iter().enumerate() {
        let Some(fld) = f.fields.get(i) else {
            continue;
        };
        let look = &fld.look;
        let mut cx = match (k, look.col) {
            (0, _) => line.x0 + look.indent,
            (_, Some(col)) => line.x0 + col,
            (_, None) => x + ROW_GAP,
        };
        cx = line.put(
            cx,
            &pad_right(&fld.label, usize::from(look.label_w)),
            fg(p.fg),
            buf,
        );
        let focused = f.focus == i;
        if focused {
            line.put(cx.saturating_sub(1), FOCUS, fg(p.border_focus), buf);
        }
        if focused && (fld.drop.open || fld.suggest.open) {
            *popup = Some((cx, line.y, fld));
        }
        let (next, at) = draw_control(buf, line, cx, fld, focused, p);
        record_field(f, i, fld, cx, next, line.y);
        cursor = cursor.or(at);
        cx = next;
        if let Some(s) = &fld.suffix {
            let color = match s.chars().next() {
                Some('✓') => p.done,
                Some('✕') => p.error,
                _ => p.fg_muted,
            };
            let gap = " ".repeat(usize::from(look.suffix_gap));
            cx = line.put(cx, &format!("{gap}{s}"), fg(color), buf);
        }
        x = cx;
    }
    cursor
}

/// The footer's keys for a form: those of the focused field, or of its open list.
pub(super) fn form_hint(f: &Form) -> String {
    if let Some(fld) = f.fields.get(f.focus).filter(|x| x.drop.open) {
        return list_hint(fld).to_owned();
    }
    if f.on_prompt() {
        return format!("{PROMPT_HINT} · esc cancel");
    }
    if f.on_select() {
        return format!("{SELECT_HINT} · esc cancel");
    }
    HINT.to_owned()
}

/// The keys of an open list; a Model's or Effort's is also typed in.
fn list_hint(fld: &Field) -> &'static str {
    match fld.kind {
        FieldKind::Choice(_) => LIST_HINT,
        _ => POPUP_HINT,
    }
}

/// The keys of a click, led by `esc` while a folder popup is open: the click first closes the
/// popup, so the `tab` or `enter` that follows moves on instead of taking a folder.
fn after_popup(f: &Form, mut keys: Vec<Action>) -> Vec<Action> {
    if f.dir_popup_open() {
        keys.insert(0, Action::Esc);
    }
    keys
}

/// A click on a field focuses it; on a select it also opens its list.
fn record_field(f: &Form, i: usize, fld: &Field, from: u16, to: u16, y: u16) {
    if fld.locked || fld.kind == FieldKind::ReadOnly || to <= from {
        return;
    }
    if fld.drop.open && f.focus == i {
        return;
    }
    let mut keys = vec![Action::Tab; f.tabs_to(i)];
    if fld.is_select() {
        keys.push(Action::DialogEnter);
    }
    super::hits::record(
        Rect {
            x: from,
            y,
            width: to - from,
            height: 1,
        },
        after_popup(f, keys),
    );
}

/// `[ value ▾ ]` or `[ text____ ]`; returns the next x and, for focused text, the cursor.
fn draw_control(
    buf: &mut Buffer,
    line: Line,
    x: u16,
    fld: &Field,
    focused: bool,
    p: &Palette,
) -> (u16, Option<Position>) {
    let read_only = fld.kind == FieldKind::ReadOnly;
    let bracket = bracket_style(focused, read_only, p);
    let x = line.put(x, "[ ", bracket, buf);
    if let FieldKind::Choice(_) = &fld.kind {
        return (draw_choice(buf, line, x, fld, bracket, p), None);
    }
    let arrow = fld.kind == FieldKind::Dropdown;
    let avail = control_avail(fld, line);
    let text = control_text(fld, avail, p);
    let text_x = x;
    let x = line.put(x, &text.shown, fg(text.color), buf);
    // A closed select is as wide as its value; there is room to type once its list is open.
    let x = if arrow && !fld.drop.open {
        x
    } else {
        let pad = "_".repeat(avail.saturating_sub(width(&text.shown)));
        line.put(x, &pad, fg(p.fg_muted), buf)
    };
    let x = if arrow {
        line.put(x, arrow_mark(fld), fg(p.fg_muted), buf)
    } else {
        x
    };
    let cursor = (focused && !read_only && (!arrow || fld.drop.open)).then(|| Position {
        x: text_x + u16::try_from(text.col).unwrap_or(0),
        y: line.y,
    });
    (line.put(x, " ]", bracket, buf), cursor)
}

/// The brackets' colour: the focus colour, muted when read-only.
fn bracket_style(focused: bool, read_only: bool, p: &Palette) -> Style {
    if focused {
        fg(p.border_focus)
    } else if read_only {
        fg(p.fg_muted)
    } else {
        fg(p.fg)
    }
}

/// `choice ▾ ]` of a choice field, after its opening bracket; a colour's name is in its hue.
/// Returns the next x.
fn draw_choice(
    buf: &mut Buffer,
    line: Line,
    x: u16,
    fld: &Field,
    bracket: Style,
    p: &Palette,
) -> u16 {
    let choice = fld.choice();
    let color = if choice.starts_with(INHERIT) {
        p.fg_muted
    } else {
        p.fg
    };
    let color = hue_of(fld, fld.selected, p).unwrap_or(color);
    let x = line.put(x, choice, fg(color), buf);
    let x = line.put(x, arrow_mark(fld), fg(p.fg_muted), buf);
    line.put(x, " ]", bracket, buf)
}

/// The hue entry `i` of a Colour field names; `None` for other fields.
fn hue_of(fld: &Field, i: usize, p: &Palette) -> Option<Color> {
    let hue = TeamColour::ALL
        .get(i)
        .filter(|_| fld.id == FieldId::Colour)?;
    Some(p.hue(*hue))
}

/// ` ▴` over an open list, ` ▾` on a closed select.
fn arrow_mark(fld: &Field) -> &'static str {
    if fld.drop.open { " ▴" } else { " ▾" }
}

/// The cells a text control's text may use inside its brackets. `Directory` and `Flags` also
/// take what the form has over its base width.
fn control_avail(fld: &Field, line: Line) -> usize {
    let inner = match fld.kind {
        FieldKind::Count => width(fld.edit.text()).max(1),
        _ => usize::from(fld.look.inner),
    };
    let extra = match fld.id {
        FieldId::Directory | FieldId::Flags => {
            let form = line.right.saturating_sub(line.x0).saturating_add(2);
            usize::from(form.saturating_sub(FORM_BASE))
        }
        _ => 0,
    };
    // A dropdown keeps two cells for ` ▾` inside the brackets.
    let arrow = if fld.kind == FieldKind::Dropdown {
        2
    } else {
        0
    };
    (inner + extra).saturating_sub(arrow)
}

/// What a text control shows on its first row: the text, its colour and the cursor's column.
struct ControlText {
    shown: String,
    color: Color,
    col: usize,
}

fn control_text(fld: &Field, avail: usize, p: &Palette) -> ControlText {
    let own = if fld.kind == FieldKind::ReadOnly {
        p.fg_muted
    } else {
        p.fg
    };
    let at = |shown: String, color: Color, col: usize| ControlText { shown, color, col };
    let empty = fld.edit.text().is_empty();
    match &fld.placeholder {
        _ if fld.kind == FieldKind::Dropdown && fld.drop.loading && empty => {
            at("loading models…".to_owned(), p.fg_muted, 0)
        }
        Some(ph) if empty => at(truncate_end(ph, avail), p.fg_muted, 0),
        // A count is short and shown whole; the cursor may sit on the space after it.
        _ if fld.kind == FieldKind::Count => {
            at(fld.edit.text().to_owned(), p.fg, fld.edit.cursor())
        }
        _ => {
            let (vis, col) = fld.edit.window(avail);
            at(vis, own, col)
        }
    }
}

/// The list under a select, or a Directory's folders (UI §4.4.1): `… N more` when it goes on,
/// and a key hint under it. It is clipped to the screen.
fn draw_popup(buf: &mut Buffer, area: Rect, at: (u16, u16), fld: &Field, right: u16, p: &Palette) {
    let popup = if fld.suggest.open {
        suggest_popup(&fld.suggest)
    } else {
        let rows = fld.drop_rows();
        Popup {
            // A choice is short, so all of it shows where the screen has room.
            most: match fld.kind {
                FieldKind::Choice(_) => rows.len(),
                _ => VISIBLE_ROWS,
            },
            rows: rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let off = fld.drop_disabled(i);
                    PopRow {
                        text: r.label(),
                        tail: if off { NEEDS_REPO } else { "" }.to_owned(),
                        color: if off {
                            Some(p.fg_muted)
                        } else {
                            hue_of(fld, i, p)
                        },
                    }
                })
                .collect(),
            cursor: fld.drop.cursor,
            hint: list_hint(fld),
        }
    };
    draw_rows_popup(buf, area, at, &popup, right, p);
}

/// One popup row: its text, a muted tail after it (`git`), and the text's colour when it
/// isn't the usual one.
struct PopRow {
    text: String,
    tail: String,
    color: Option<Color>,
}

/// What a popup shows: its rows, the highlighted one and the key hint under it.
pub(super) struct Popup {
    rows: Vec<PopRow>,
    cursor: usize,
    hint: &'static str,
    /// The most rows shown at once.
    most: usize,
}

/// A Directory field's folder popup, as the forms and the first-run wizard both draw it.
pub(super) fn suggest_popup(s: &DirSuggest) -> Popup {
    let rows = s.rows.iter().map(|r| PopRow {
        text: r.label.clone(),
        tail: if r.is_git { GIT_TAIL } else { "" }.to_owned(),
        color: None,
    });
    Popup {
        rows: rows.collect(),
        cursor: s.cursor,
        hint: SUGGEST_HINT,
        most: VISIBLE_ROWS,
    }
}

/// A popup of rows under a field, shared by every select and the Directory popup.
pub(super) fn draw_rows_popup(
    buf: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    popup: &Popup,
    right: u16,
    p: &Palette,
) {
    let Some(geo) = popup_geometry(popup, area, (x, y)) else {
        return;
    };
    let r = geo.rect;
    let inside = Style::default().fg(p.fg).bg(p.bg_panel);
    draw_box(buf, r, "", &LIGHT, fg(p.border_focus), inside);
    let shown = popup.rows.iter().enumerate().skip(geo.first);
    for (n, row) in shown.take(geo.shown) {
        let ry = r.y + 1 + u16::try_from(n - geo.first).unwrap_or(0);
        let row_area = Rect {
            x: r.x + 1,
            y: ry,
            width: r.width.saturating_sub(2),
            height: 1,
        };
        let focused = n == popup.cursor;
        let delta = isize::try_from(n).unwrap_or(0) - isize::try_from(popup.cursor).unwrap_or(0);
        let style = if focused {
            p.selected().fg(p.fg)
        } else {
            inside
        };
        draw_popup_row(buf, row_area, row, (focused, delta), style, p);
    }
    if geo.more > 0 {
        draw_more_line(buf, r, geo.more, inside.fg(p.fg_muted));
    }
    // Under the box, over whatever the form has there; from further left when it needs the room.
    let need = u16::try_from(width(popup.hint)).unwrap_or(u16::MAX);
    let hint_x = r.x.min(right.saturating_sub(need));
    let hint_w = usize::from(right.saturating_sub(hint_x));
    let hint_style = Style::default().fg(p.fg_muted).bg(p.bg_panel);
    let hint = pad_right(popup.hint, hint_w);
    put(buf, hint_x, r.bottom(), &hint, hint_w, hint_style);
}

/// `… N more · ↓ scroll`, the last line inside the box `r`.
fn draw_more_line(buf: &mut Buffer, r: Rect, more: usize, style: Style) {
    let w = usize::from(r.width.saturating_sub(2));
    let text = format!(" … {more} more · ↓ scroll");
    put(
        buf,
        r.x + 1,
        r.y + r.height.saturating_sub(2),
        &pad_right(&text, w),
        w,
        style,
    );
}

/// Where a popup goes and which of its rows show.
struct PopupGeo {
    rect: Rect,
    /// The first row shown, so the highlight stays in view.
    first: usize,
    /// How many rows show.
    shown: usize,
    /// Rows left below the ones shown.
    more: usize,
}

/// The popup's box under the field at `(x, y)`, kept on screen and showing as many rows as
/// the screen leaves below the field (the box's border and the hint line take three); `None`
/// when not even one row fits.
fn popup_geometry(popup: &Popup, area: Rect, (x, y): (u16, u16)) -> Option<PopupGeo> {
    let top = y + 1;
    let room = usize::from(area.bottom().saturating_sub(top)).saturating_sub(3);
    let total = popup.rows.len();
    let (first, shown, more) = (1..=popup.most.min(total)).rev().find_map(|cap| {
        let first = (popup.cursor + 1).saturating_sub(cap);
        let shown = total.saturating_sub(first).min(cap);
        let more = total.saturating_sub(first + shown);
        (shown + usize::from(more > 0) <= room).then_some((first, shown, more))
    })?;
    let longest = popup
        .rows
        .iter()
        .map(|r| width(&r.text) + width(&r.tail))
        .max()
        .unwrap_or(0);
    let w = u16::try_from(longest.max(POPUP_MIN) + 4)
        .unwrap_or(u16::MAX)
        .min(area.width);
    let h = u16::try_from(shown + usize::from(more > 0) + 2).unwrap_or(u16::MAX);
    let x = x.min(area.right().saturating_sub(w));
    let rect = Rect {
        x,
        y: top,
        width: w,
        height: h,
    };
    Some(PopupGeo {
        rect,
        first,
        shown,
        more,
    })
}

/// One popup row: the focus mark and text padded to the box, then the muted tail; a click on
/// it presses the keys that take it (`delta` rows from the highlight, then `enter`).
fn draw_popup_row(
    buf: &mut Buffer,
    area: Rect,
    row: &PopRow,
    (focused, delta): (bool, isize),
    style: Style,
    p: &Palette,
) {
    super::hits::record(area, super::hits::row_keys(delta));
    let text = format!("{}{}", if focused { FOCUS } else { " " }, row.text);
    let w = usize::from(area.width);
    // On the highlight's wash the text keeps its colour and the bar takes the row's.
    let plain = if focused {
        style
    } else {
        style.fg(row.color.unwrap_or(p.fg))
    };
    put(buf, area.x, area.y, &pad_right(&text, w), w, plain);
    if let Some(color) = row.color.filter(|_| focused) {
        put(buf, area.x, area.y, FOCUS, w, style.fg(color));
    }
    if !row.tail.is_empty() {
        let tail_x = area.x + u16::try_from(width(&text)).unwrap_or(0);
        let room = usize::from(area.right().saturating_sub(tail_x));
        put(buf, tail_x, area.y, &row.tail, room, style.fg(p.fg_muted));
    }
}

/// `fix N errors to save` or the key hint, then `[ Save ]  [ Cancel ]` at the right.
fn draw_buttons(buf: &mut Buffer, line: Line, f: &Form, p: &Palette) {
    let errors = f.error_count();
    let (left, color) = match errors {
        0 if f.on_prompt() => (PROMPT_HINT.to_owned(), p.fg_muted),
        // An open list has its own hint under it.
        0 if f.list_open() => (String::new(), p.fg_muted),
        0 if f.on_select() => (SELECT_HINT.to_owned(), p.fg_muted),
        0 => (HINT.to_owned(), p.fg_muted),
        1 => ("fix 1 error to save".to_owned(), p.error),
        n => (format!("fix {n} errors to save"), p.error),
    };
    let save = Button {
        label: format!("[ {} ]", f.save_label),
        focused: f.on_save(),
        enabled: errors == 0 && !f.saving,
        keys: vec![Action::Save],
    };
    let cancel = Button {
        label: "[ Cancel ]".to_owned(),
        focused: f.on_cancel(),
        enabled: true,
        keys: if f.list_open() {
            vec![Action::Esc; 2]
        } else {
            after_popup(f, vec![Action::Esc])
        },
    };
    button_row::draw(buf, line, BUTTONS_MARGIN, (&left, color), [save, cancel], p);
}

/// The New chooser: entries, a blank line and the key hint.
pub(super) fn draw_chooser(buf: &mut Buffer, area: Rect, c: &Chooser, p: &Palette) {
    let longest = c.items.iter().map(|i| width(&i.label)).max().unwrap_or(0);
    let w = u16::try_from(longest + 4)
        .unwrap_or(u16::MAX)
        .max(CHOOSER_WIDTH);
    let r = frame_box(buf, area, w, c.items.len() + 2, &c.title, p);
    let x0 = r.x + 1;
    let right = r.right().saturating_sub(1);
    for (i, item) in c.items.iter().enumerate() {
        let y = r.y + 1 + u16::try_from(i).unwrap_or(u16::MAX);
        let line = Line { x0, y, right };
        let focused = i == c.focus;
        let delta = isize::try_from(i).unwrap_or(0) - isize::try_from(c.focus).unwrap_or(0);
        super::hits::record(
            Rect {
                x: x0,
                y,
                width: r.width.saturating_sub(2),
                height: 1,
            },
            super::hits::row_keys(delta),
        );
        if focused {
            line.put(x0, FOCUS, fg(p.border_focus), buf);
        }
        let style = if !item.enabled {
            fg(p.fg_muted)
        } else if focused {
            p.selected().fg(p.fg)
        } else {
            fg(p.fg)
        };
        line.put(x0 + 2, &item.label, style, buf);
    }
    let y = r.bottom().saturating_sub(2);
    Line { x0, y, right }.put(x0 + 1, CHOOSER_HINT, fg(p.fg_muted), buf);
}
