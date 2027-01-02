//! The org tree as rows (UI §2.2, §4.1.5): one indented line per node, with its roll-up, and the
//! lines under an agent that carry a problem or a notice.

use duohive_core::event::AgentView;
use duohive_core::names::{AgentName, NodeName};
use duohive_core::org::{AgentDef, NodeKey, Role, RoleKey, Team};
use duohive_core::status::{AgentState, Status};
use duohive_core::time::Millis;

use crate::filter::Filter;
use crate::format::{age_of, format_age, one_line};
use crate::model::{SPACE_RETRY, UiModel};

const OPEN: &str = "▾ ";
const FOLDED: &str = "▸ ";
const EMPTY_ROLE: &str = "no agents yet · n to add one or ask Duo";
/// The indent of a role inside a team, and of the lines under Duo's row.
const ROLE_INDENT: &str = "  ";
/// An agent's indent under a role in a team, which puts its glyph one cell past the role's mark.
const AGENT_IN_TEAM: &str = "   ";
/// An agent's indent under a role directly under Duo.
const AGENT_IN_ROOT_ROLE: &str = " ";
/// A line under an agent starts at the agent's name: two cells past its indent (the glyph and a
/// space).
const UNDER_NAME: &str = "  ";
/// Hint after an error on Duo's row (D17): Duo's CLI is set in Edit org.
const DUO_ERROR_HINT: &str = " · e Edit org";
/// Hint after an error on an agent's row (D16, UI §4.12): `space` gives work, which
/// starts a fresh session.
const AGENT_ERROR_HINT: &str = " · space retry · s stop";
/// A reason the engine already ends with `· space` (a worktree that couldn't be created).
const SPACE_SUFFIX: &str = " · space";
const STOP_HINT: &str = " · s stop";
const FIX_HINT: &str = " · e to fix";
const HINT_SEP: &str = " · ";

/// What a folded team or role says of a task waiting for an agent in it, which `space` on
/// the group would not open.
fn waiting_inside(m: &UiModel, roles: &[Role]) -> Option<String> {
    let inside = |a: &AgentName| {
        roles
            .iter()
            .any(|r| r.agents.iter().any(|def| &def.name == a))
    };
    let held: Vec<_> = m.give_later.iter().filter(|h| inside(&h.agent)).collect();
    match held.as_slice() {
        [] => None,
        [one] => Some(format!("task waiting for {}", one.agent)),
        many => Some(format!("{} tasks waiting", many.len())),
    }
}

/// What the line under `agent` says while tasks wait to be given to it again.
fn waiting_for(m: &UiModel, agent: &AgentName) -> Option<String> {
    match m.give_later.iter().filter(|h| &h.agent == agent).count() {
        0 => None,
        1 => Some(format!("task waiting{SPACE_RETRY}")),
        n => Some(format!("{n} tasks waiting{SPACE_RETRY}")),
    }
}

/// What a tree row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeRowKind {
    /// Duo, at the root.
    Duo,
    /// A team.
    Team,
    /// A role.
    Role,
    /// An agent.
    Agent,
    /// The line under an agent: a notice, such as an untested CLI version, or a task
    /// waiting to be given to it again (under a folded group too).
    Notice,
    /// The line under an agent: its error or configuration problem.
    Problem,
    /// The line under a role with no agents.
    EmptyRole,
    /// An org with no teams or roles (the message itself is in the agent pane).
    EmptyOrg,
    /// The line when the filter keeps no agent.
    FilterEmpty,
}

/// One line of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    /// What the row shows.
    pub kind: TreeRowKind,
    /// The node, on node rows only (detail lines can't be selected).
    pub key: Option<NodeKey>,
    /// The indent before the label: spaces only, never connectors.
    pub prefix: String,
    /// The label, uncut: `▾ name` for a group, `⬢ name` for Duo, the name for an agent, the
    /// text for a detail line.
    pub label: String,
    /// At the right edge: a group's roll-up or `(n)`, or Duo's need-you count.
    pub right: String,
    /// Messages waiting for the row's agent (`✉ N`, UI §2.2); 0 on other rows.
    pub inbox: u32,
    /// An agent's time in its state (`2m`); empty on other rows or when unknown.
    pub time: String,
    /// An agent's last reply on one line, when the row shows it.
    pub reply: Option<String>,
}

impl TreeRow {
    fn node(kind: TreeRowKind, key: NodeKey, prefix: &str, label: String, right: String) -> Self {
        Self {
            kind,
            key: Some(key),
            prefix: prefix.to_owned(),
            label,
            right,
            inbox: 0,
            time: String::new(),
            reply: None,
        }
    }

    fn detail(kind: TreeRowKind, prefix: String, label: String) -> Self {
        Self {
            kind,
            key: None,
            prefix,
            label,
            right: String::new(),
            inbox: 0,
            time: String::new(),
            reply: None,
        }
    }
}

struct Ctx<'a> {
    m: &'a UiModel,
    compact: bool,
    show_replies: bool,
    now: Millis,
    rows: Vec<TreeRow>,
}

/// Every row of the tree, top to bottom. `compact` is the 32-column pane, which has no replies.
pub fn tree_rows(m: &UiModel, compact: bool, show_replies: bool, now: Millis) -> Vec<TreeRow> {
    let mut c = Ctx {
        m,
        compact,
        show_replies,
        now,
        rows: Vec::new(),
    };
    c.duo();
    let Visible { teams, roots } = visible(m);
    if filter_keeps_nothing(m, &teams, &roots) {
        let label = format!("no agent is {} · esc clears the filter", m.filter.word());
        c.rows.push(TreeRow::detail(
            TreeRowKind::FilterEmpty,
            ROLE_INDENT.to_owned(),
            label,
        ));
    }
    for (team, roles) in &teams {
        let agents: Vec<&AgentView> = team.roles.iter().flat_map(|r| c.views(r)).collect();
        let key = NodeKey::Team(team.name.clone());
        let folded = m.folded.contains(&key);
        let count = team.roles.iter().map(|r| r.agents.len()).sum();
        let row = Ctx::group_row(
            TreeRowKind::Team,
            key,
            "",
            &team.name,
            &agents,
            folded.then_some(count),
        );
        c.rows.push(row);
        if folded {
            c.notice(ROLE_INDENT, waiting_inside(m, &team.roles));
            continue;
        }
        for role in roles {
            let key = RoleKey {
                team: Some(team.name.clone()),
                role: role.name.clone(),
            };
            c.role(role, key);
        }
    }
    for role in &roots {
        let key = RoleKey {
            team: None,
            role: role.name.clone(),
        };
        c.role(role, key);
    }
    c.rows
}

/// The teams and roles the filter keeps, in order: a role when it keeps one of its agents, a
/// team when it keeps a role. The painter, the arrow keys and the hit test all walk this, so they agree on what is shown.
pub(crate) struct Visible<'a> {
    /// Each kept team with its kept roles.
    pub teams: Vec<(&'a Team, Vec<&'a Role>)>,
    /// The kept roles directly under Duo.
    pub roots: Vec<&'a Role>,
}

/// What the filter keeps of `m`'s org.
pub(crate) fn visible(m: &UiModel) -> Visible<'_> {
    let filter = m.filter;
    let keeps = |r: &&Role| {
        filter == Filter::Off || r.agents.iter().any(|a| filter.matches(m.view(&a.name)))
    };
    let teams = m
        .org
        .teams
        .iter()
        .map(|t| (t, t.roles.iter().filter(keeps).collect::<Vec<_>>()))
        .filter(|(_, roles)| filter == Filter::Off || !roles.is_empty())
        .collect();
    let roots = m.org.roles.iter().filter(keeps).collect();
    Visible { teams, roots }
}

/// Whether an active filter keeps no agent at all, Duo included.
pub(crate) fn filter_keeps_nothing(
    m: &UiModel,
    teams: &[(&Team, Vec<&Role>)],
    roots: &[&Role],
) -> bool {
    m.filter != Filter::Off
        && teams.is_empty()
        && roots.is_empty()
        && !m.filter.matches(m.view(&m.org.duo.name))
}

impl Ctx<'_> {
    fn views(&self, role: &Role) -> Vec<&AgentView> {
        role.agents
            .iter()
            .filter_map(|a| self.m.agents.get(&a.name))
            .collect()
    }

    fn notice(&mut self, prefix: &str, text: Option<String>) {
        if let Some(text) = text {
            let row = TreeRow::detail(TreeRowKind::Notice, prefix.to_owned(), text);
            self.rows.push(row);
        }
    }

    fn duo(&mut self) {
        let m = self.m;
        let duo = &m.org.duo;
        let need = m.needs_you.len();
        let right = match need {
            0 => "nothing needs you".to_owned(),
            1 => "1 needs you".to_owned(),
            n => format!("{n} need you"),
        };
        self.rows.push(TreeRow::node(
            TreeRowKind::Duo,
            NodeKey::Duo,
            "",
            format!("⬢ {}", duo.name),
            right,
        ));
        let view = m.view(&duo.name);
        if let Some((kind, text)) = Self::line_under(view, true) {
            self.rows
                .push(TreeRow::detail(kind, ROLE_INDENT.to_owned(), text));
        }
    }

    /// A team's or role's row: `▾ name` or `▸ name`, and at the right its roll-up (a role in a
    /// team shows none while unfolded) or, folded with nothing to roll up, its agent count.
    fn group_row(
        kind: TreeRowKind,
        key: NodeKey,
        prefix: &str,
        name: &NodeName,
        agents: &[&AgentView],
        folded: Option<usize>,
    ) -> TreeRow {
        let mark = if folded.is_some() { FOLDED } else { OPEN };
        let rolled = roll_up(agents);
        let right = match folded {
            Some(n) if rolled.is_empty() => format!("({n})"),
            _ => rolled,
        };
        TreeRow::node(kind, key, prefix, format!("{mark}{name}"), right)
    }

    fn role(&mut self, role: &Role, key: RoleKey) {
        let nested = key.team.is_some();
        let (prefix, agent_prefix) = if nested {
            (ROLE_INDENT, AGENT_IN_TEAM)
        } else {
            ("", AGENT_IN_ROOT_ROLE)
        };
        let key = NodeKey::Role(key);
        let folded = self.m.folded.contains(&key);
        let views = self.views(role);
        let mut row = Self::group_row(
            TreeRowKind::Role,
            key,
            prefix,
            &role.name,
            &views,
            folded.then_some(role.agents.len()),
        );
        if nested && !folded {
            row.right.clear();
        }
        self.rows.push(row);
        if folded {
            let waiting = waiting_inside(self.m, std::slice::from_ref(role));
            self.notice(&format!("{prefix}{ROLE_INDENT}"), waiting);
            return;
        }
        let under = format!("{agent_prefix}{UNDER_NAME}");
        if role.agents.is_empty() {
            self.rows.push(TreeRow::detail(
                TreeRowKind::EmptyRole,
                under.clone(),
                EMPTY_ROLE.to_owned(),
            ));
        }
        let shown: Vec<&AgentDef> = role
            .agents
            .iter()
            .filter(|a| self.m.filter.matches(self.m.view(&a.name)))
            .collect();
        for agent in shown {
            let view = self.m.view(&agent.name);
            let line = Self::line_under(view, false);
            let problem = matches!(line, Some((TreeRowKind::Problem, _)));
            let reply = view
                .last_reply
                .as_deref()
                .filter(|_| self.show_replies && !self.compact && !problem)
                .map(one_line);
            self.rows.push(TreeRow {
                inbox: view.inbox,
                time: age_of(&view.status, self.now)
                    .map(format_age)
                    .unwrap_or_default(),
                reply,
                ..TreeRow::node(
                    TreeRowKind::Agent,
                    NodeKey::Agent(agent.name.clone()),
                    agent_prefix,
                    agent.name.to_string(),
                    String::new(),
                )
            });
            if let Some((kind, text)) = line {
                self.rows.push(TreeRow::detail(kind, under.clone(), text));
            }
            self.notice(&under, waiting_for(self.m, &agent.name));
        }
    }

    /// The line under a Duo or agent row, if any: its error or problem, else its notice.
    fn line_under(view: &AgentView, is_duo: bool) -> Option<(TreeRowKind, String)> {
        let s = &view.status;
        let error = s
            .error
            .as_deref()
            .filter(|_| s.state == AgentState::Errored);
        if let Some(e) = error {
            let text = if is_duo {
                with_hint(e, DUO_ERROR_HINT)
            } else if e.ends_with(SPACE_SUFFIX) {
                format!("{e}{STOP_HINT}")
            } else {
                with_hint(e, AGENT_ERROR_HINT)
            };
            return Some((TreeRowKind::Problem, text));
        }
        if let Some(p) = &view.problem {
            let p = if p.starts_with('✕') {
                p.clone()
            } else {
                format!("✕ {p}")
            };
            return Some((TreeRowKind::Problem, with_hint(&p, FIX_HINT)));
        }
        view.notice
            .as_ref()
            .map(|n| (TreeRowKind::Notice, n.clone()))
    }
}

/// `text` with `hint` appended, unless it already carries one.
fn with_hint(text: &str, hint: &str) -> String {
    if text.contains(HINT_SEP) {
        text.to_owned()
    } else {
        format!("{text}{hint}")
    }
}

/// The roll-up (D12): `● n`, `◆ n`, `◷ n`, `✕ n`, non-zero only, after `~` or a space.
pub fn roll_up(agents: &[&AgentView]) -> String {
    let counts = roll_up_counts(agents);
    let parts: Vec<String> = counts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(g, n)| format!("{g} {n}"))
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let screen = agents
        .iter()
        .any(|v| v.status.from_screen && rolled_up(&v.status).is_some());
    format!("{}{}", if screen { '~' } else { ' ' }, parts.join(" "))
}

/// Working, waiting, quiet and errored counts, in roll-up order.
pub fn roll_up_counts(agents: &[&AgentView]) -> [(char, usize); 4] {
    let mut counts = [('●', 0), ('◆', 0), ('◷', 0), ('✕', 0)];
    for v in agents {
        if let Some(i) = rolled_up(&v.status) {
            counts[i].1 += 1;
        }
    }
    counts
}

/// Which roll-up count a status adds to, if any.
fn rolled_up(s: &Status) -> Option<usize> {
    match (s.quiet, s.state) {
        (true, _) => Some(2),
        (false, AgentState::Working) => Some(0),
        (false, AgentState::Waiting) => Some(1),
        (false, AgentState::Errored) => Some(3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use duohive_core::org::NodeKey;
    use duohive_core::testkit::n;

    use super::*;
    use crate::fixtures::{NOW, mins, spec_model, status, view};

    fn kinds(rows: &[TreeRow]) -> Vec<TreeRowKind> {
        rows.iter().map(|r| r.kind).collect()
    }

    #[test]
    fn rows_have_indent_prefixes_and_no_connectors() {
        use TreeRowKind::*;
        let m = spec_model();
        let rows = tree_rows(&m, false, true, NOW);
        assert_eq!(
            kinds(&rows),
            [
                Duo, Team, Role, Agent, Agent, Role, Agent, Role, Agent, Agent, Agent
            ]
        );
        assert_eq!(rows[3].key, Some(NodeKey::Agent(n("auth-service"))));
        assert_eq!(rows[3].prefix, "   ");
        assert_eq!(rows[8].prefix, " ", "an agent under a root role");
        assert_eq!(rows[2].prefix, "  ");
        assert_eq!(rows[1].prefix, "");
        assert_eq!(rows[1].label, "▾ Payments");
        assert_eq!(rows[2].label, "▾ Backend");
        assert_eq!(rows[1].right, " ● 1 ◆ 1");
        assert_eq!(
            rows[2].right, "",
            "a role in a team has no roll-up while unfolded"
        );
        assert_eq!(rows[0].label, "⬢ Duo");
        assert_eq!(rows[0].right, "2 need you");
        assert!(rows.iter().all(|r| !r.prefix.contains(['├', '└', '│'])));
    }

    #[test]
    fn duo_says_when_nothing_needs_you() {
        let mut m = spec_model();
        m.needs_you.clear();
        assert_eq!(
            tree_rows(&m, false, true, NOW)[0].right,
            "nothing needs you"
        );
    }

    #[test]
    fn one_item_needs_you_in_the_singular() {
        let mut m = spec_model();
        m.needs_you.truncate(1);
        assert_eq!(tree_rows(&m, false, true, NOW)[0].right, "1 needs you");
    }

    #[test]
    fn an_agents_reply_and_time_are_fields_of_its_row() {
        let m = spec_model();
        let rows = tree_rows(&m, false, true, NOW);
        assert_eq!(rows[3].time, "2m");
        assert_eq!(rows[3].reply.as_deref(), Some("Running go test ./..."));
        assert_eq!(rows[4].reply.as_deref(), Some("Allow edit to api.go?"));
        assert_eq!(rows[6].time, "1d");
        assert_eq!(rows[6].reply, None);
    }

    #[test]
    fn replies_are_dropped_when_off_or_compact() {
        let m = spec_model();
        for (compact, show) in [(false, false), (true, true)] {
            let rows = tree_rows(&m, compact, show, NOW);
            assert!(rows.iter().all(|r| r.reply.is_none()), "{compact} {show}");
        }
    }

    #[test]
    fn a_folded_group_without_a_roll_up_shows_its_count() {
        let mut m = spec_model();
        m.folded.insert(NodeKey::Role(RoleKey {
            team: Some(NodeName::parse("Payments").unwrap()),
            role: NodeName::parse("QA").unwrap(),
        }));
        let rows = tree_rows(&m, false, true, NOW);
        let qa = rows.iter().find(|r| r.label == "▸ QA").expect("QA row");
        assert_eq!(qa.right, "(1)");
        m.folded
            .insert(NodeKey::Team(NodeName::parse("Payments").unwrap()));
        let rows = tree_rows(&m, false, true, NOW);
        let team = rows.iter().find(|r| r.label == "▸ Payments").unwrap();
        assert_eq!(
            team.right, " ● 1 ◆ 1",
            "a folded group with a roll-up shows it"
        );
    }

    #[test]
    fn a_problem_line_is_indented_under_the_name_and_hides_the_reply() {
        let mut m = spec_model();
        let mut v = view(status(AgentState::Errored, mins(2)));
        v.status.error = Some("claude not found (code 127)".to_owned());
        v.last_reply = Some("old reply".to_owned());
        m.agents.insert(n("auth-service"), v);
        let rows = tree_rows(&m, false, true, NOW);
        assert_eq!(rows[3].reply, None);
        assert_eq!(rows[4].kind, TreeRowKind::Problem);
        assert_eq!(rows[4].key, None);
        assert_eq!(rows[4].prefix, "     ");
        assert!(
            rows[4].label.ends_with(AGENT_ERROR_HINT),
            "{}",
            rows[4].label
        );
    }

    #[test]
    fn a_notice_is_a_line_and_keeps_the_reply() {
        let mut m = spec_model();
        let mut v = view(status(AgentState::Working, mins(2)));
        v.notice = Some("claude 2.3 untested".to_owned());
        v.last_reply = Some("hello".to_owned());
        m.agents.insert(n("auth-service"), v);
        let rows = tree_rows(&m, false, true, NOW);
        assert_eq!(rows[3].reply.as_deref(), Some("hello"));
        assert_eq!(rows[4].kind, TreeRowKind::Notice);
        assert_eq!(rows[4].prefix, "     ");
    }

    #[test]
    fn a_role_directly_under_duo_is_a_top_level_row_with_a_roll_up() {
        let m = spec_model();
        let rows = tree_rows(&m, false, true, NOW);
        assert_eq!(rows[7].kind, TreeRowKind::Role);
        assert_eq!(rows[7].prefix, "");
        assert_eq!(rows[7].right, "~● 1 ◷ 1");
    }

    #[test]
    fn the_filter_keeps_duo_and_matching_groups_only() {
        let mut m = spec_model();
        m.filter = Filter::Finished;
        let rows = tree_rows(&m, false, true, NOW);
        let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["⬢ Duo", "▾ Generalist", "squad-2"]);
        m.agents
            .insert(n("squad-2"), view(status(AgentState::Stopped, mins(3))));
        let rows = tree_rows(&m, false, true, NOW);
        assert_eq!(rows[1].kind, TreeRowKind::FilterEmpty);
        assert_eq!(
            rows[1].label,
            "no agent is finished · esc clears the filter"
        );
    }

    #[test]
    fn an_empty_org_is_duo_alone() {
        let m = UiModel::new(duohive_core::org::Org::blank(
            duohive_core::cli_kind::CliKind::Claude,
        ));
        let rows = tree_rows(&m, false, true, NOW);
        assert_eq!(kinds(&rows), [TreeRowKind::Duo]);
    }

    #[test]
    fn an_empty_role_has_a_line_under_it() {
        let mut m = spec_model();
        m.org.roles[0].agents.clear();
        let rows = tree_rows(&m, false, true, NOW);
        let at = rows
            .iter()
            .position(|r| r.kind == TreeRowKind::EmptyRole)
            .unwrap();
        assert_eq!(rows[at].prefix, "   ");
        assert_eq!(rows[at].label, EMPTY_ROLE);
    }
}
