//! Where a form's rows go (UI §4.4.1): the prompt's box is as tall as its text and the screen
//! allow, and a form taller than the screen shows the rows around the focused field, its
//! buttons always under them. Drawing, keys and the mouse all ask here.

use ratatui::layout::Rect;
use ratatui::style::Color;

use super::form::{TEXT_X, centred};
use super::text_box::{self, BORDER_ROWS, FOCUSED_ROWS, MIN_ROWS, Part};
use crate::format::width;
use crate::forms::{FieldId, FieldKind, Form};
use crate::theme::Palette;

/// One line inside a form.
pub(super) enum Row<'a> {
    Blank,
    Text(u16, String, Color),
    Stacked(&'a str, Option<&'a str>, usize),
    Fields(Vec<usize>),
    /// A row of the prompt's box.
    Prompt,
    Buttons,
}

/// The prompt's box: which field it is, and the part of it on screen.
pub(super) struct PromptBox {
    pub(super) field: usize,
    pub(super) part: Part,
}

/// A form laid out on a screen.
pub(super) struct Layout<'a> {
    pub(super) frame: Rect,
    /// The prompt's box, when any of it shows.
    pub(super) prompt: Option<PromptBox>,
    rows: Vec<Row<'a>>,
    /// The first row shown.
    first: usize,
    /// Rows shown from there; the button row follows them when the form scrolls.
    view: usize,
}

impl Layout<'_> {
    /// The rows on screen and their lines.
    pub(super) fn shown(&self) -> impl Iterator<Item = (&Row<'_>, u16)> {
        let body = self.rows.iter().skip(self.first).take(self.view);
        let pinned = self.rows.len() > self.first + self.view;
        let buttons = self.rows.last().filter(|_| pinned);
        let last = self.frame.bottom().saturating_sub(1);
        body.chain(buttons)
            .zip(self.frame.y.saturating_add(1)..last)
    }
}

/// Lays `f` out on `screen`.
pub(super) fn layout<'a>(screen: Rect, f: &'a Form, p: &Palette) -> Layout<'a> {
    let room = usize::from(screen.height).saturating_sub(2);
    let width = centred(screen, f.width, 0).width;
    let box_width = width.saturating_sub(2 * (1 + TEXT_X));
    let text_rows = prompt_rows(f, box_width, room, p);
    let built = build(f, p, text_rows);
    let total = built.rows.len();
    let frame = centred(screen, f.width, total);
    let (first, view) = if total <= room {
        (0, total)
    } else {
        window(&built, f, room.saturating_sub(1))
    };
    let prompt = built.prompt.and_then(|(field, start)| {
        let end = start + text_rows + BORDER_ROWS;
        let (from, to) = (start.max(first), end.min(first + view));
        let cells = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        (from < to).then(|| PromptBox {
            field,
            part: Part {
                cells: Rect {
                    x: frame.x.saturating_add(1 + TEXT_X),
                    y: frame
                        .y
                        .saturating_add(1)
                        .saturating_add(cells(from - first)),
                    width: box_width,
                    height: cells(to - from),
                },
                above: cells(from - start),
                rows: cells(end - start),
            },
        })
    });
    Layout {
        frame,
        prompt,
        rows: built.rows,
        first,
        view,
    }
}

/// The cells the prompt's text is drawn in, for its keys and the mouse: none on a screen too
/// small for its box. `None` for a form with no prompt.
pub(crate) fn prompt_area(screen: Rect, f: &Form) -> Option<Rect> {
    f.fields.iter().find(|x| x.kind == FieldKind::Prompt)?;
    let shown = layout(screen, f, &Palette::mono()).prompt;
    Some(shown.map_or_else(Rect::default, |b| {
        text_box::text_area(Rect {
            height: b.part.rows,
            ..b.part.cells
        })
    }))
}

/// The part of [`prompt_area`] on screen, which takes the clicks: a form too tall for the
/// screen cuts the box off above its buttons.
pub(crate) fn prompt_shown(screen: Rect, f: &Form) -> Option<Rect> {
    let part = layout(screen, f, &Palette::mono()).prompt?.part;
    Some(prompt_area(screen, f)?.intersection(part.cells))
}

/// Rows of text in the prompt's box: what the text needs, up to what the other rows leave of
/// the screen. Written in, it keeps [`FOCUSED_ROWS`] and the fields above it scroll away.
fn prompt_rows(f: &Form, box_width: u16, room: usize, p: &Palette) -> usize {
    let Some(prompt) = f.fields.iter().find(|x| x.kind == FieldKind::Prompt) else {
        return 0;
    };
    let empty = build(f, p, 0);
    let spare = room.saturating_sub(empty.rows.len());
    let most = if f.on_prompt() {
        // The box's border and the button row always show, and what is under the box when
        // the screen has room for it.
        let whole = room.saturating_sub(BORDER_ROWS + 1);
        let above = empty.prompt.map_or(0, |(_, start)| start);
        let under = empty.rows.len().saturating_sub(above + BORDER_ROWS + 1);
        let with_under = whole.saturating_sub(under).max(MIN_ROWS);
        spare.max(FOCUSED_ROWS).min(with_under).min(whole)
    } else {
        spare.max(MIN_ROWS)
    };
    text_box::rows_for(&prompt.editor, text_box::text_cells(box_width), most)
}

/// The rows shown of a form too tall for its screen: the first of them, and `view` in all.
/// The focused field shows with what is under it; the prompt and the buttons take the end, and
/// so does a prompt's use, which changes what the lines above the buttons say.
fn window(built: &Built, f: &Form, view: usize) -> (usize, usize) {
    let most = built.rows.len().saturating_sub(1).saturating_sub(view);
    let first = match (built.prompt, built.focus) {
        (Some((_, start)), _) if f.on_prompt() => most.min(start),
        (_, Some((start, _))) if f.focused_is(FieldId::Goal) => most.min(start),
        (_, Some((_, end))) => end.saturating_sub(view).min(most),
        (_, None) => most,
    };
    (first, view)
}

/// A form's rows, and where in them the prompt and the focused field are.
struct Built<'a> {
    rows: Vec<Row<'a>>,
    /// The prompt's field and the first row of its box.
    prompt: Option<(usize, usize)>,
    /// The focused field's own row and the row after its last; `None` on a button.
    focus: Option<(usize, usize)>,
}

/// The rows of a form, top to bottom, with `text_rows` rows of prompt.
fn build<'a>(f: &'a Form, p: &Palette, text_rows: usize) -> Built<'a> {
    let mut out = vec![Row::Blank];
    let mut prompt = None;
    let mut focus = None;
    let level_w = f.stacked.iter().map(|(l, _)| width(l)).max().unwrap_or(0);
    for group in groups(f) {
        let Some((at, first)) = group.first().and_then(|i| Some((*i, f.fields.get(*i)?))) else {
            continue;
        };
        if first.look.blank_before {
            out.push(Row::Blank);
        }
        if let Some(h) = &first.look.heading {
            out.push(Row::Text(TEXT_X, h.clone(), p.fg));
            // Only the agent form stacks prompts, and its one heading is theirs.
            out.extend(
                f.stacked
                    .iter()
                    .map(|(l, t)| Row::Stacked(l.as_str(), t.as_deref(), level_w)),
            );
        }
        let under = first.look.indent + first.look.label_w;
        let notes: Vec<Row<'a>> = group
            .iter()
            .filter_map(|i| f.fields.get(*i))
            .filter_map(|fld| match (&fld.error, &fld.note) {
                (Some(e), _) => Some(Row::Text(under, format!("✕ {e}"), p.error)),
                (None, Some(n)) => Some(Row::Text(under, n.clone(), p.fg_muted)),
                (None, None) => None,
            })
            .collect();
        let focused = group.contains(&f.focus);
        let at_row = out.len();
        if first.kind == FieldKind::Prompt {
            prompt = Some((at, out.len()));
            out.extend((0..text_rows + BORDER_ROWS).map(|_| Row::Prompt));
        } else {
            out.push(Row::Fields(group));
        }
        out.extend(notes);
        if focused {
            focus = Some((at_row, out.len()));
        }
    }
    out.push(Row::Blank);
    for line in [&f.goal_line, &f.footer].into_iter().flatten() {
        out.push(Row::Text(TEXT_X, line.clone(), p.fg));
    }
    if let Some(r) = &f.rejected {
        out.push(Row::Text(TEXT_X, format!("✕ {r}"), p.error));
    }
    out.push(Row::Buttons);
    Built {
        rows: out,
        prompt,
        focus,
    }
}

/// Field indexes by line: a field drawn on the previous one's line joins its group.
fn groups(f: &Form) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, fld) in f.fields.iter().enumerate() {
        match out.last_mut() {
            Some(g) if fld.look.same_row => g.push(i),
            _ => out.push(vec![i]),
        }
    }
    out
}
