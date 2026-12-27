//! The org tree drawn (UI §4.1.5): Duo, team, role and agent rows.

use duohive_core::colour::TeamColour;
use duohive_core::names::NodeName;
use duohive_core::org::{AgentDef, Fields, NodeKey, Role, Team};
use duohive_core::status::AgentState;
use duohive_core::testkit::n;
use ratatui::buffer::{Buffer, Cell};
use ratatui::style::Modifier;

use crate::fixtures::{
    ago, cols, ctx, five_agent_org, lines_of, mins, render_buffer, render_lines, status, view,
};
use crate::focus::{AgentMode, Pane};
use crate::model::UiModel;
use crate::theme::Palette;

fn role(name: &str, agents: &[&str]) -> Role {
    Role {
        name: NodeName::parse(name).unwrap(),
        defaults: Fields::default(),
        agents: agents
            .iter()
            .map(|a| AgentDef {
                name: n(a),
                fields: Fields::default(),
                goal: false,
            })
            .collect(),
        color: None,
    }
}

/// UI §4.1.5's mock: auth-service selected with `✉1`, Design folded.
fn mock_model() -> UiModel {
    let mut m = five_agent_org();
    m.org.teams.push(Team {
        name: NodeName::parse("Design").unwrap(),
        defaults: Fields::default(),
        roles: vec![role("UX", &["ux-1", "ux-2"])],
        color: None,
    });
    for name in ["ux-1", "ux-2"] {
        m.agents
            .insert(n(name), view(status(AgentState::Stopped, mins(3))));
    }
    m.folded
        .insert(NodeKey::Team(NodeName::parse("Design").unwrap()));
    m.agents.get_mut(&n("auth-service")).unwrap().last_reply =
        Some("Running go test ./... in services/auth".to_owned());
    m.agents.get_mut(&n("infra-1")).unwrap().status.since = ago(mins(60));
    m.agents.get_mut(&n("infra-1")).unwrap().last_reply = Some("Deployed v2".to_owned());
    m.agents.get_mut(&n("infra-2")).unwrap().status.since = ago(mins(9));
    m.agents.get_mut(&n("infra-2")).unwrap().last_reply = Some("Applying plan…".to_owned());
    m.agents.get_mut(&n("pay-qa")).unwrap().status.since = ago(mins(24 * 60));
    m.org.teams[0].color = Some(TeamColour::Teal);
    m.org.teams[1].color = Some(TeamColour::Violet);
    m
}

/// The org pane's lines (rows 2.. of the 100×30 screen), 50 columns each.
fn pane(m: &UiModel, w: u16, h: u16, width: usize) -> Vec<String> {
    render_lines(m, &ctx(), w, h)
        .iter()
        .skip(2)
        .map(|l| cols(l, width))
        .collect()
}

fn org_cells(buf: &Buffer, y: usize) -> Vec<&Cell> {
    (1..49)
        .map(|x| &buf[(x, u16::try_from(y).unwrap())])
        .collect()
}

fn find_row(lines: &[String], text: &str) -> usize {
    lines
        .iter()
        .position(|l| cols(l, 50).contains(text))
        .unwrap_or_else(|| panic!("no row with {text}"))
}

#[test]
fn the_tree_matches_the_spec_mock_at_50_columns() {
    let rows = pane(&mock_model(), 100, 30, 50);
    assert_eq!(
        rows[..12],
        [
            "┃ ⬢ Duo  ◦ idle                       2 need you ┃",
            "┃ ▾ Payments ─────────────────────────── ● 1 ◆ 1 ┃",
            "┃   ▾ Backend                                    ┃",
            "┃▌   ● auth-service ✉1   2m  Running go test ./… ┃",
            "┃    ◆ billing-api       4m  Allow edit to api.… ┃",
            "┃   ▾ QA                                         ┃",
            "┃    ○ pay-qa            1d                      ┃",
            "┃ ▾ Platform ─────────────────────────────── ● 1 ┃",
            "┃   ▾ Infra                                      ┃",
            "┃    ✓ infra-1           1h  Deployed v2         ┃",
            "┃    ● infra-2           9m  Applying plan…      ┃",
            "┃ ▸ Design ───────────────────────────────── (2) ┃",
        ]
    );
}

#[test]
fn the_32_column_pane_has_no_replies_and_the_time_at_the_edge() {
    let rows = pane(&mock_model(), 80, 24, 32);
    assert_eq!(
        rows[..4],
        [
            "┃ ⬢ Duo  ◦ idle     2 need you ┃",
            "┃ ▾ Payments ───────── ● 1 ◆ 1 ┃",
            "┃   ▾ Backend                  ┃",
            "┃▌   ● auth-service ✉1      2m ┃",
        ]
    );
    assert!(rows.iter().all(|r| !r.contains("Running")));
}

#[test]
fn names_and_times_line_up_across_agents() {
    let rows = pane(&mock_model(), 100, 30, 50);
    let time_at = |text: &str, time: &str| {
        let row = &rows[find_row(&rows, text)];
        row[..row.find(time).unwrap() + time.len()].chars().count()
    };
    assert_eq!(time_at("auth-service", "2m"), time_at("pay-qa", "1d"));
    assert_eq!(time_at("infra-1", "1h"), time_at("billing-api", "4m"));
}

#[test]
fn a_team_name_is_bold_in_its_hue_and_the_rule_is_the_hue_at_65_percent() {
    let mut m = mock_model();
    m.selected = NodeKey::Agent(n("billing-api"));
    let buf = render_buffer(&m, &ctx(), 100, 30);
    let lines = lines_of(&buf);
    let y = find_row(&lines[2..], "▾ Payments") + 2;
    let p = Palette::dark();
    let teal = p.hue(TeamColour::Teal);
    let row = org_cells(&buf, y);
    let name = row.iter().find(|c| c.symbol() == "P").unwrap();
    assert_eq!(name.fg, teal);
    assert!(name.modifier.contains(Modifier::BOLD));
    let rule = row.iter().find(|c| c.symbol() == "─").unwrap();
    assert_eq!(rule.fg, p.tint_with(teal, 65));
    // A role inside a team has no rule.
    let y = find_row(&lines[2..], "▾ Backend") + 2;
    assert!(org_cells(&buf, y).iter().all(|c| c.symbol() != "─"));
}

#[test]
fn a_selected_team_has_the_bar_a_30_percent_wash_and_a_bold_emphasised_name() {
    let mut m = mock_model();
    m.selected = NodeKey::Team(NodeName::parse("Payments").unwrap());
    let buf = render_buffer(&m, &ctx(), 100, 30);
    let lines = lines_of(&buf);
    let y = find_row(&lines[2..], "▾ Payments") + 2;
    let p = Palette::dark();
    assert_eq!(buf[(1, u16::try_from(y).unwrap())].symbol(), "▌");
    assert_eq!(
        buf[(1, u16::try_from(y).unwrap())].fg,
        p.hue(TeamColour::Teal)
    );
    for c in org_cells(&buf, y) {
        assert_eq!(c.bg, p.tint(TeamColour::Teal, 30));
    }
    let row = org_cells(&buf, y);
    let name = row.iter().find(|c| c.symbol() == "P").unwrap();
    assert_eq!(name.fg, p.emphasis());
    assert!(name.modifier.contains(Modifier::BOLD));
    let mark = row.iter().find(|c| c.symbol() == "▾").unwrap();
    assert_eq!(mark.fg, p.fg);
}

#[test]
fn duos_selected_row_has_the_manager_wash() {
    let mut m = mock_model();
    m.selected = NodeKey::Duo;
    let buf = render_buffer(&m, &ctx(), 100, 30);
    let p = Palette::dark();
    for c in org_cells(&buf, 2) {
        assert_eq!(c.bg, p.tint_manager(26));
    }
    assert_eq!(buf[(1, 2)].fg, p.manager);
}

#[test]
fn the_selected_agent_row_is_one_line_and_nothing_moves() {
    let mut m = mock_model();
    m.agents.get_mut(&n("billing-api")).unwrap().problem = Some("not found".to_owned());
    let at = |m: &UiModel| pane(m, 100, 30, 50);
    let selected = at(&m);
    m.selected = NodeKey::Agent(n("pay-qa"));
    let other = at(&m);
    assert_eq!(selected.len(), other.len());
    for text in ["billing-api", "✕ not found", "pay-qa", "infra-2", "Design"] {
        assert_eq!(find_row(&selected, text), find_row(&other, text), "{text}");
    }
}

#[test]
fn the_typed_row_is_the_only_solid_row() {
    let mut m = mock_model();
    m.focus.pane = Pane::Agent;
    m.focus.agent_mode = AgentMode::Typing;
    let buf = render_buffer(&m, &ctx(), 100, 30);
    let lines = lines_of(&buf);
    let p = Palette::dark();
    let solid = p.tint_with(p.hue(TeamColour::Teal), 45);
    let y = find_row(&lines[2..], "auth-service") + 2;
    for c in org_cells(&buf, y) {
        assert_eq!(c.bg, solid);
    }
    let others = (2..14).filter(|r| *r != y);
    for r in others {
        assert!(org_cells(&buf, r).iter().all(|c| c.bg != solid), "row {r}");
    }
}

#[test]
fn a_long_name_is_cut_in_the_middle_and_the_time_stays_at_the_edge() {
    let mut m = mock_model();
    let long = &"x".repeat(40);
    m.org.teams[0].roles[0].agents[0].name = n(long);
    let v = view(status(AgentState::Working, mins(2)));
    m.agents
        .insert(n(long), duohive_core::event::AgentView { inbox: 12, ..v });
    m.selected = NodeKey::Agent(n(long));
    let rows = pane(&m, 80, 24, 32);
    let row = &rows[find_row(&rows, "…")];
    assert!(row.contains("✉12"), "{row}");
    assert!(row.ends_with("2m ┃"), "{row}");
    assert_eq!(row.chars().count(), 32, "{row}");
}

#[test]
fn a_problem_wraps_to_three_lines_keeping_its_hint_at_32_columns() {
    let mut m = mock_model();
    m.agents.get_mut(&n("billing-api")).unwrap().problem =
        Some("✕ ~/code/billing-service/a/very/long/path not found with extra words".to_owned());
    let rows = pane(&m, 80, 24, 32);
    let at = find_row(&rows, "billing-api");
    let under: Vec<&String> = rows[at + 1..]
        .iter()
        .take_while(|r| r.contains("  "))
        .take(3)
        .collect();
    assert_eq!(under.len(), 3, "{rows:#?}");
    assert!(
        rows[at + 3].contains("e to fix") || rows[at + 3].contains('…'),
        "{rows:#?}"
    );
    // The row after the three lines is the next node.
    assert!(
        rows[at + 4].contains("▸") || rows[at + 4].contains("QA"),
        "{rows:#?}"
    );
}

#[test]
fn a_long_notice_wraps_to_three_lines_in_muted() {
    let mut m = mock_model();
    m.agents.get_mut(&n("pay-qa")).unwrap().notice = Some(
        "notice: claude 2.3 untested (tested up to 2.1) and more words to make it wrap onto lines"
            .to_owned(),
    );
    let buf = render_buffer(&m, &ctx(), 80, 24);
    let rows: Vec<String> = lines_of(&buf).iter().skip(2).map(|l| cols(l, 32)).collect();
    let at = find_row(&rows, "pay-qa");
    assert!(rows[at + 1].contains("notice: claude"), "{rows:#?}");
    assert!(
        rows[at + 3].contains("lines") || rows[at + 3].contains('…'),
        "{rows:#?}"
    );
    let y = u16::try_from(at + 3).unwrap();
    let cell = (2..30)
        .map(|x| &buf[(x, y)])
        .find(|c| c.symbol() != " ")
        .unwrap();
    assert_eq!(cell.fg, Palette::dark().fg_muted);
}

#[test]
fn the_glyph_of_a_working_agent_spins_and_stands_still_with_reduce_motion() {
    let mut c = ctx();
    c.settings.reduce_motion = false;
    c.spinner = 2;
    let m = mock_model();
    let lines = render_lines(&m, &c, 100, 30);
    assert!(lines.iter().any(|l| l.contains("◑ auth-service")));
    c.settings.reduce_motion = true;
    let lines = render_lines(&m, &c, 100, 30);
    assert!(lines.iter().any(|l| l.contains("● auth-service")));
}

/// A model whose tree is taller than the 80×24 pane, the last agent with a problem line.
fn tall_model() -> UiModel {
    let mut m = mock_model();
    let names: Vec<String> = (1..=14).map(|i| format!("extra-{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    m.org.roles.push(role("Many", &refs));
    for name in &names {
        m.agents
            .insert(n(name), view(status(AgentState::Idle, mins(3))));
    }
    m.agents.get_mut(&n("extra-14")).unwrap().problem = Some("not found".to_owned());
    m.screen = ratatui::layout::Rect::new(0, 0, 80, 24);
    m
}

#[test]
fn the_selected_row_and_its_problem_lines_stay_on_screen_in_a_short_pane() {
    let mut m = tall_model();
    m.selected = NodeKey::Agent(n("extra-14"));
    let rows = pane(&m, 80, 24, 32);
    let at = find_row(&rows, "extra-14");
    assert!(rows[at + 1].contains("✕ not found"), "{rows:#?}");
}

#[test]
fn the_wheel_scrolls_the_tree_and_the_selection_stays() {
    let mut m = tall_model();
    m.selected = NodeKey::Agent(n("auth-service"));
    crate::render::org_wheel(&mut m, false, 3);
    assert_eq!(m.selected, NodeKey::Agent(n("auth-service")));
    let rows = pane(&m, 80, 24, 32);
    assert!(rows[..10].iter().all(|r| !r.contains("⬢ Duo")), "{rows:#?}");
    assert!(m.org_scroll.is_some());
}

#[test]
fn a_filter_that_keeps_nothing_still_draws_duo_and_says_so() {
    let mut m = mock_model();
    m.filter = crate::filter::Filter::Finished;
    m.agents
        .insert(n("infra-1"), view(status(AgentState::Stopped, mins(3))));
    let rows = pane(&m, 100, 30, 50);
    assert!(rows[0].contains("⬢ Duo"), "{rows:#?}");
    assert!(
        rows[1].contains("no agent is finished · esc clears the filter"),
        "{rows:#?}"
    );
}

#[test]
fn a_filter_keeps_folded_groups_with_their_roll_up() {
    let mut m = mock_model();
    m.filter = crate::filter::Filter::NeedYou;
    let rows = pane(&m, 100, 30, 50);
    assert!(rows.iter().any(|r| r.contains("▾ Payments ─")), "{rows:#?}");
    assert!(
        rows.iter().all(|r| !r.contains("auth-service")),
        "{rows:#?}"
    );
}

#[test]
fn a_role_directly_under_duo_alone_draws_with_its_rule_and_roll_up() {
    let mut m = mock_model();
    m.org.teams.clear();
    m.org.roles.push(role("Solo", &["solo-1"]));
    m.agents
        .insert(n("solo-1"), view(status(AgentState::Working, mins(1))));
    m.selected = NodeKey::Duo;
    let rows = pane(&m, 100, 30, 50);
    assert_eq!(
        rows[1], "┃ ▾ Solo ─────────────────────────────────── ● 1 ┃",
        "{rows:#?}"
    );
    assert_eq!(
        rows[2], "┃  ● solo-1   1m                                 ┃",
        "{rows:#?}"
    );
}

#[test]
fn an_empty_org_draws_duo_alone() {
    let m = crate::fixtures::model_for(duohive_core::org::Org::blank(
        duohive_core::cli_kind::CliKind::Claude,
    ));
    let rows = pane(&m, 100, 30, 50);
    assert_eq!(
        rows[0],
        "┃▌⬢ Duo  ◦ idle                nothing needs you ┃"
    );
    assert!(rows[1].trim_matches(['┃', ' ']).is_empty(), "{rows:#?}");
}

#[test]
fn a_click_on_a_notice_scrolled_to_the_top_still_selects_its_agent() {
    let mut m = tall_model();
    m.agents.get_mut(&n("pay-qa")).unwrap().notice = Some("notice: untested".to_owned());
    m.selected = NodeKey::Agent(n("auth-service"));
    // The wheel left the notice as the first row on screen, its agent's row just above it.
    let rows = crate::tree::tree_rows(&m, true, false, crate::fixtures::NOW);
    let notice = rows
        .iter()
        .position(|r| r.kind == crate::tree::TreeRowKind::Notice)
        .unwrap();
    m.org_scroll = Some((notice, m.selected.clone()));
    let first = &pane(&m, 80, 24, 32)[0];
    assert!(first.contains("notice: untested"), "{first}");
    let at = ratatui::layout::Position { x: 8, y: 2 };
    let hit = crate::render::org_hit(&m, at).expect("the visible notice belongs to an agent");
    assert_eq!(hit.key, NodeKey::Agent(n("pay-qa")));
    assert!(!hit.on_mark);
}

#[test]
fn duos_status_is_not_overwritten_in_a_narrow_pane_with_a_long_name() {
    let mut org = duohive_core::org::Org::blank(duohive_core::cli_kind::CliKind::Claude);
    org.duo.name = n("coordinator");
    let m = crate::fixtures::model_for(org);
    let rows = pane(&m, 80, 24, 32);
    assert!(rows[0].contains("◦ idle"), "{}", rows[0]);
    assert!(rows[0].contains("⬢ coordinator"), "{}", rows[0]);
    assert_eq!(rows[0].chars().count(), 32, "{}", rows[0]);
}
