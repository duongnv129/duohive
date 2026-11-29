//! The org pane: the inline tree (UI §4.1.5), Needs you pinned at its bottom.

use duohive_core::org::{NodeKey, Org};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

use super::{
    At, RenderCtx, draw_box, fg, focus_title, glyph_color, needs_you, pane_style, put, put_pieces,
    state_color,
};
use crate::focus::{AgentMode, Layout, Pane};
use crate::format::{
    marker, status_glyph, status_word, truncate_end, truncate_middle, width, wrap_capped,
};
use crate::model::UiModel;
use crate::theme::{Look, Palette};
use crate::tree::{TreeRow, TreeRowKind, tree_rows};

/// An error, a problem or a notice wraps onto at most this many lines.
const MAX_LINES: usize = 3;
/// The time's cells at the end of an agent's row, right-aligned.
const TIME_CELLS: usize = 4;
/// The name and `✉ n` column is at most this wide (UI §4.1.5).
const NAME_COLUMN_MAX: usize = 18;
/// A reply needs at least this many cells.
const REPLY_MIN: usize = 8;
/// Cells between the time and the reply, and between the name column and the time.
const REPLY_GAP: usize = 2;
/// The rule between a team's name and its roll-up, as a share of the hue over `bg`.
const RULE_PERCENT: u8 = 65;
/// On `dark`, the typed row's background: the hue's share over `bg` (Duo's `manager` is lighter).
const TYPED_TEAM: u8 = 45;
const TYPED_DUO: u8 = 30;

/// Where one tree row goes.
struct Slot {
    x: u16,
    y: u16,
    /// Content width: the inside less the padding cell on each side.
    width: usize,
}

/// Draws the org pane: the inline tree (UI §4.1.5).
pub(super) fn draw(buf: &mut Buffer, l: &Layout, m: &UiModel, ctx: &RenderCtx, replies: bool) {
    draw_tree(buf, l, m, ctx, replies);
}

/// The pane's frame, its title and Needs you, which the tree and Needs you share: the whole pane's
/// rectangle and how many rows of it are the org's own, or `None` when it is too small.
pub(super) fn draw_frame(
    buf: &mut Buffer,
    l: &Layout,
    m: &UiModel,
    ctx: &RenderCtx,
) -> Option<(Rect, usize)> {
    let p = &ctx.palette;
    let r = Rect {
        height: l.org.height + l.needs_you.height,
        ..l.org
    };
    let (lines, border, inside) = pane_style(p, m.focus.pane == Pane::Org);
    draw_box(buf, r, "Org", lines, border, inside);
    if m.focus.pane == Pane::Org {
        focus_title(buf, r, "Org", p);
    }
    needs_you::draw(buf, l.needs_you, m, ctx, l.compact);
    (r.width >= 6 && l.org.height >= 2).then(|| (r, usize::from(l.org.height - 1)))
}

fn draw_tree(buf: &mut Buffer, l: &Layout, m: &UiModel, ctx: &RenderCtx, replies: bool) {
    let p = &ctx.palette;
    let Some((r, tree_h)) = draw_frame(buf, l, m, ctx) else {
        return;
    };
    let tree_h = u16::try_from(tree_h).unwrap_or(u16::MAX);
    let content = usize::from(r.width - 4);
    let rows = wrap_problems(tree_rows(m, l.compact, replies, ctx.now), content);
    let cols = agent_cols(&rows, content, replies && !l.compact);
    let skip = top_row(&rows, m, usize::from(tree_h));
    let typing = m.focus.pane == Pane::Agent && m.focus.agent_mode == AgentMode::Typing;
    for (i, row) in rows.iter().skip(skip).take(usize::from(tree_h)).enumerate() {
        let y = r.y + 1 + u16::try_from(i).unwrap_or(u16::MAX);
        let inner = Rect {
            x: r.x + 1,
            y,
            width: r.width - 2,
            height: 1,
        };
        if let (Some(d), Some(key)) = (&m.drag, &row.key) {
            // A valid target while dragging: marked in the bar column too, not by colour alone.
            if crate::input::drop_valid(m, &d.node, key) {
                buf.set_style(inner, p.selected());
                put(buf, inner.x, y, "▹", 1, fg(p.fg));
            }
        }
        let selected = row.key.as_ref() == Some(&m.selected);
        let paint = Paint::of(p, &m.org, row.key.as_ref(), selected, selected && typing);
        if selected {
            if let Some(fill) = paint.fill {
                buf.set_style(inner, fill);
            }
            put(buf, inner.x, y, "▌", 1, fg(paint.bar));
        }
        let slot = Slot {
            x: r.x + 2,
            y,
            width: content,
        };
        draw_row(buf, &slot, row, (m, ctx), &cols, &paint);
    }
}

/// How a row is painted (UI §4.1.5): selected, a wash, the `▌` bar and bold name; typed into, solid.
struct Paint {
    selected: bool,
    /// The wash or the solid fill across the row; none under `auto` and `NO_COLOR` unless typed.
    fill: Option<Style>,
    /// The `▌` bar's colour.
    bar: Color,
    /// Every text on the row in this colour, when the row is selected or typed into.
    flat: Option<Color>,
    /// The node's hue (`manager` for Duo), none without one.
    hue: Option<Color>,
    /// The bold name's colour on a selected row.
    name: Color,
}

impl Paint {
    fn of(p: &Palette, org: &Org, key: Option<&NodeKey>, selected: bool, typed: bool) -> Self {
        let paints = matches!(p.look, Look::Dark | Look::Light);
        let (hue, wash) = match key.map(|k| (k, org.colour_of(k))) {
            Some((NodeKey::Duo, _)) | None => (Some(p.manager), p.tint_manager(26)),
            Some((_, None)) => (None, p.tint_manager(26)),
            Some((_, Some(c))) => (Some(p.hue(c)), p.tint(c, 30)),
        };
        let bar = hue.unwrap_or(p.fg);
        let fill_hue = hue.unwrap_or(p.fg);
        if typed {
            // The whole row solid with white text: the hue itself on `light`, the hue deepened
            // over `bg` on `dark` (Duo's lighter `manager` deeper still) so white holds 4.5:1;
            // reverse video without colour.
            let white = Color::Rgb(255, 255, 255);
            let (fill, text) = if paints {
                let bg = match (p.look, key) {
                    (Look::Dark, Some(NodeKey::Duo) | None) => p.tint_with(fill_hue, TYPED_DUO),
                    (Look::Dark, _) => p.tint_with(fill_hue, TYPED_TEAM),
                    _ => fill_hue,
                };
                (Style::default().bg(bg), white)
            } else {
                // The fill carries the colour too, so the cells no text lands on (the gaps
                // between columns, the padding) reverse to the same colour as the text.
                (fg(fill_hue).add_modifier(Modifier::REVERSED), fill_hue)
            };
            return Self {
                selected,
                fill: Some(fill),
                bar: text,
                flat: Some(text),
                hue,
                name: text,
            };
        }
        Self {
            selected,
            fill: (selected && paints).then(|| Style::default().bg(wash)),
            bar,
            flat: selected.then_some(p.fg),
            hue,
            name: p.emphasis(),
        }
    }

    /// `base`, or the row's flat colour when it is selected or typed into.
    fn colour(&self, base: Color) -> Color {
        self.flat.unwrap_or(base)
    }

    /// The row's name: bold; at rest in `rest`, selected in the emphasis colour (typed into: the
    /// row's text colour).
    fn name_style(&self, rest: Color) -> Style {
        let c = if self.selected { self.name } else { rest };
        fg(c).add_modifier(Modifier::BOLD)
    }
}

/// The widths the agent rows share (UI §4.1.5): their name column, and where the time and the
/// reply start.
struct AgentCols {
    /// The cells from the end of a name's start to the time column: the longest `name ✉n`,
    /// at most [`NAME_COLUMN_MAX`].
    name: usize,
    /// Where the names start on the deepest rows.
    name_x: usize,
    /// Where the time cell starts, counted from the start of the content.
    time_x: usize,
    /// The cells the reply has, or 0 when the pane draws none.
    reply: usize,
}

fn envelope(waiting: u32) -> String {
    if waiting == 0 {
        String::new()
    } else {
        format!(" ✉{waiting}")
    }
}

/// The agent columns for `rows` in `content` cells. With `replies` on and room for one
/// ([`REPLY_MIN`] cells) the time follows the name column and the reply fills the rest; otherwise
/// the time is right-aligned at the edge.
fn agent_cols(rows: &[TreeRow], content: usize, replies: bool) -> AgentCols {
    let agents = || rows.iter().filter(|r| r.kind == TreeRowKind::Agent);
    let name_x = agents().map(|r| width(&r.prefix) + 2).max().unwrap_or(2);
    let longest = agents()
        .map(|r| width(&r.label) + width(&envelope(r.inbox)))
        .max()
        .unwrap_or(0);
    let edge = content.saturating_sub(TIME_CELLS);
    let wanted = longest.min(NAME_COLUMN_MAX);
    let time_x = name_x + wanted + 1;
    let reply = content.saturating_sub(time_x + TIME_CELLS + REPLY_GAP);
    if replies && reply >= REPLY_MIN {
        return AgentCols {
            name: wanted,
            name_x,
            time_x,
            reply,
        };
    }
    let room = edge.saturating_sub(name_x + 1);
    AgentCols {
        name: wanted.min(room),
        name_x,
        time_x: edge,
        reply: 0,
    }
}

/// What a pointer press on the org tree landed on (OIT-D5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OrgHit {
    /// The node of the row, or of the node above when the press is on a line under it.
    pub key: NodeKey,
    /// The press is on a team's or role's `▾` `▸` mark.
    pub on_mark: bool,
}

/// What is under `at` in the tree, as [`draw`] lays it out; a line under a node (a problem, a
/// notice) belongs to the node above it.
pub(super) fn hit(l: &Layout, m: &UiModel, replies: bool, at: Position) -> Option<OrgHit> {
    let r = l.org;
    if r.width < 6 || r.height < 2 || at.y <= r.y {
        return None;
    }
    let tree_h = usize::from(r.height - 1);
    let row = usize::from(at.y - r.y - 1);
    if row >= tree_h {
        return None;
    }
    let content = usize::from(r.width - 4);
    let rows = wrap_problems(tree_rows(m, l.compact, replies, m.now), content);
    let skip = top_row(&rows, m, tree_h);
    let under = rows.get(skip + row)?;
    // The owner of a line under a node may itself be above the first row on screen.
    let key = rows
        .iter()
        .take(skip + row + 1)
        .rev()
        .find_map(|r| r.key.clone())?;
    let mark_x = usize::from(r.x) + 2 + width(&under.prefix);
    let on_mark = under.key.is_some()
        && matches!(under.kind, TreeRowKind::Team | TreeRowKind::Role)
        && (mark_x..mark_x + 2).contains(&usize::from(at.x));
    Some(OrgHit { key, on_mark })
}

/// Problems and notices wrap onto up to three lines rather than lose their hint (UI §4.12:
/// errors show how to fix them).
fn wrap_problems(rows: Vec<TreeRow>, content: usize) -> Vec<TreeRow> {
    rows.into_iter()
        .flat_map(|row| {
            if !matches!(row.kind, TreeRowKind::Problem | TreeRowKind::Notice) {
                return vec![row];
            }
            let room = content.saturating_sub(width(&row.prefix));
            wrap_capped(&row.label, room, MAX_LINES)
                .into_iter()
                .map(|label| TreeRow {
                    label,
                    ..row.clone()
                })
                .collect()
        })
        .collect()
}

/// The first row to show: where the wheel left the tree while the same node stays selected,
/// else the one that keeps the selection on screen.
fn top_row(rows: &[TreeRow], m: &UiModel, height: usize) -> usize {
    match &m.org_scroll {
        Some((top, key)) if *key == m.selected => (*top).min(rows.len().saturating_sub(height)),
        _ => scroll(rows, &m.selected, height),
    }
}

/// The tree after one wheel tick: the top row moves by `lines`, the selection stays.
pub(super) fn wheel(l: &Layout, m: &mut UiModel, replies: bool, up: bool, lines: usize) {
    let r = l.org;
    if r.width < 6 || r.height < 2 {
        return;
    }
    let height = usize::from(r.height - 1);
    let content = usize::from(r.width - 4);
    let rows = wrap_problems(tree_rows(m, l.compact, replies, m.now), content);
    let top = top_row(&rows, m, height);
    let most = rows.len().saturating_sub(height);
    let next = if up {
        top.saturating_sub(lines)
    } else {
        (top + lines).min(most)
    };
    m.org_scroll = Some((next, m.selected.clone()));
}

/// The first row to show, so the selected row and all its detail lines stay on screen.
fn scroll(rows: &[TreeRow], selected: &NodeKey, height: usize) -> usize {
    let at = rows
        .iter()
        .position(|r| r.key.as_ref() == Some(selected))
        .unwrap_or(0);
    let details = rows
        .iter()
        .skip(at + 1)
        .take_while(|r| r.key.is_none())
        .count();
    (at + 1 + details).saturating_sub(height).min(at)
}

fn draw_row(
    buf: &mut Buffer,
    s: &Slot,
    row: &TreeRow,
    (m, ctx): (&UiModel, &RenderCtx),
    cols: &AgentCols,
    paint: &Paint,
) {
    let p = &ctx.palette;
    let x0 = s.x + u16::try_from(width(&row.prefix)).unwrap_or(0);
    let room = s.width.saturating_sub(width(&row.prefix));
    match row.kind {
        TreeRowKind::Duo => draw_duo_row(buf, s, row, (m, ctx), paint),
        TreeRowKind::Team | TreeRowKind::Role => draw_group_row(buf, s, row, ctx, paint),
        TreeRowKind::Agent => draw_agent_row(buf, s, row, (m, ctx), cols, paint),
        TreeRowKind::Problem => {
            let text = truncate_end(&row.label, room);
            put(buf, x0, s.y, &text, room, fg(p.error));
        }
        TreeRowKind::Notice
        | TreeRowKind::EmptyRole
        | TreeRowKind::EmptyOrg
        | TreeRowKind::FilterEmpty => {
            let text = truncate_end(&row.label, room);
            put(buf, x0, s.y, &text, room, fg(p.fg_muted));
        }
    }
}

/// `⬢ Duo  ◦ idle` and, at the right edge, `2 need you` (UI §4.1.5).
fn draw_duo_row(
    buf: &mut Buffer,
    s: &Slot,
    row: &TreeRow,
    (m, ctx): (&UiModel, &RenderCtx),
    paint: &Paint,
) {
    let p = &ctx.palette;
    let status = &m.view(&m.org.duo.name).status;
    let word = format!(" {}", status_word(status));
    // The status (a space, the marker, the glyph and the word) is reserved before the name is
    // cut; the need-you text then takes what is left, right-aligned, or is dropped.
    let state_w = 3 + width(&word);
    let head = fg(paint.colour(p.accent_duo)).add_modifier(Modifier::BOLD);
    let label = truncate_middle(&row.label, s.width.saturating_sub(state_w).max(1));
    let x = put(buf, s.x, s.y, &label, s.width, head);
    let x = put(buf, x, s.y, " ", 1, fg(p.fg));
    let mark = marker(status).to_string();
    let x = put(buf, x, s.y, &mark, 1, fg(paint.colour(p.fg)));
    let glyph = status_glyph(status, ctx.spinner()).to_string();
    let state = if paint.flat.is_some() {
        paint.colour(p.fg)
    } else {
        state_color(p, status)
    };
    let x = put(buf, x, s.y, &glyph, 1, fg(state));
    let used = usize::from(x - s.x);
    let x = put(
        buf,
        x,
        s.y,
        &word,
        s.width.saturating_sub(used),
        fg(paint.colour(p.fg_muted)),
    );
    let right = width(&row.right);
    let used = usize::from(x - s.x);
    if used + 1 + right <= s.width {
        let rx = s.x + u16::try_from(s.width - right).unwrap_or(0);
        put(
            buf,
            rx,
            s.y,
            &row.right,
            right,
            fg(paint.colour(p.fg_muted)),
        );
    }
}

/// A team or role: `▾ name`, its rule (a team and a root role) and its roll-up or `(n)`.
fn draw_group_row(buf: &mut Buffer, s: &Slot, row: &TreeRow, ctx: &RenderCtx, paint: &Paint) {
    let p = &ctx.palette;
    let x0 = s.x + u16::try_from(width(&row.prefix)).unwrap_or(0);
    let room = s.width.saturating_sub(width(&row.prefix));
    let hue = paint.hue.unwrap_or(p.fg);
    let mark_style = fg(paint.colour(hue)).add_modifier(Modifier::BOLD);
    let (mark, name) = row.label.split_at(row.label.find(' ').map_or(0, |i| i + 1));
    let x = put(buf, x0, s.y, mark, room, mark_style);
    let roll = row.right.trim_start();
    let roll_w = width(roll);
    let reserved = if roll_w == 0 { 0 } else { roll_w + 1 };
    let name_room = room.saturating_sub(width(mark) + reserved);
    let name = truncate_middle(name, name_room);
    let x = put(buf, x, s.y, &name, name_room, paint.name_style(hue));
    if roll_w > 0 {
        let at = At {
            x: s.x + u16::try_from(s.width.saturating_sub(roll_w)).unwrap_or(0),
            y: s.y,
            room: roll_w,
        };
        draw_roll_up(buf, at, roll, p, paint.flat);
    }
    if row.prefix.is_empty() && row.kind != TreeRowKind::Agent {
        let start = usize::from(x - s.x) + 1;
        let end = s.width.saturating_sub(reserved);
        if end > start {
            let rule = "─".repeat(end - start);
            let colour = paint.flat.unwrap_or_else(|| p.tint_with(hue, RULE_PERCENT));
            put(
                buf,
                s.x + u16::try_from(start).unwrap_or(0),
                s.y,
                &rule,
                end - start,
                fg(colour),
            );
        }
    }
}

/// An agent: the state glyph, the name, `✉n`, the time and the reply (UI §4.1.5).
fn draw_agent_row(
    buf: &mut Buffer,
    s: &Slot,
    row: &TreeRow,
    (m, ctx): (&UiModel, &RenderCtx),
    cols: &AgentCols,
    paint: &Paint,
) {
    let p = &ctx.palette;
    let Some(NodeKey::Agent(agent)) = &row.key else {
        return;
    };
    let status = &m.view(agent).status;
    let pw = width(&row.prefix);
    let gx = s.x + u16::try_from(pw).unwrap_or(0);
    if pw > 0 {
        let mark = marker(status).to_string();
        put(buf, gx - 1, s.y, &mark, 1, fg(paint.colour(p.fg)));
    }
    let glyph = status_glyph(status, ctx.spinner()).to_string();
    put(
        buf,
        gx,
        s.y,
        &glyph,
        1,
        fg(paint.colour(state_color(p, status))),
    );
    let env = envelope(row.inbox);
    let cap = (cols.name_x + cols.name).saturating_sub(pw + 2);
    let name = truncate_middle(&row.label, cap.saturating_sub(width(&env)));
    let name_style = if paint.selected {
        paint.name_style(p.fg)
    } else {
        fg(p.fg)
    };
    let nx = put(buf, gx + 2, s.y, &name, cap, name_style);
    put(
        buf,
        nx,
        s.y,
        &env,
        cap.saturating_sub(width(&name)),
        fg(paint.colour(p.fg)),
    );
    let time = format!("{:>TIME_CELLS$}", row.time);
    let tx = s.x + u16::try_from(cols.time_x).unwrap_or(0);
    put(
        buf,
        tx,
        s.y,
        &time,
        TIME_CELLS,
        fg(paint.colour(p.fg_muted)),
    );
    if let Some(reply) = row.reply.as_deref().filter(|_| cols.reply > 0) {
        let rx = tx + u16::try_from(TIME_CELLS + REPLY_GAP).unwrap_or(0);
        let text = truncate_end(reply, cols.reply);
        put(
            buf,
            rx,
            s.y,
            &text,
            cols.reply,
            fg(paint.colour(p.fg_muted)),
        );
    }
}

/// A roll-up, each `glyph count` pair in its glyph's colour; the `~` marker in plain text. With
/// `flat` every cell takes that colour.
fn draw_roll_up(buf: &mut Buffer, at: At, text: &str, p: &Palette, flat: Option<Color>) {
    let mut current = p.fg;
    let pieces = text.chars().map(|c| {
        if matches!(c, '●' | '◆' | '◷' | '✕') {
            current = glyph_color(p, c);
        }
        let color = flat.unwrap_or(if c == '~' { p.fg } else { current });
        (c.to_string(), color)
    });
    put_pieces(buf, at, pieces.collect::<Vec<_>>());
}
