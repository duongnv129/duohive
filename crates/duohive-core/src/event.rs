//! What the engine tells the UI (TD §3.2).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::adapter::{CliPresence, ModelList};
use crate::alert::Alert;
use crate::card::{Card, CardId, CardOutcome};
use crate::chat::ChatEntry;
use crate::cli_kind::CliKind;
use crate::inbox::{MessageId, Sender};
use crate::names::AgentName;
use crate::org::Org;
use crate::org::RoleKey;
use crate::ports::OrgFileError;
use crate::restore::ViewState;
use crate::session_catalog::SessionInfo;
use crate::status::{AgentState, Status};
use crate::time::Millis;
use crate::tool::{CallId, Given, ToolResult};
use crate::worktree::{TaskId, WorktreeRow};

/// What the UI shows for one agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentView {
    /// State and overlays.
    pub status: Status,
    /// The last reply, if any.
    pub last_reply: Option<String>,
    /// A notice such as an untested CLI version.
    pub notice: Option<String>,
    /// A configuration problem on the row.
    pub problem: Option<String>,
    /// The CLI its session was launched on, which the org's may no longer be; `None` when unknown.
    pub cli: Option<CliKind>,
    /// The worktree the agent runs in, if any.
    pub worktree: Option<TaskId>,
    /// A delivery is waiting on the agent.
    pub delivery_pending: bool,
    /// Messages waiting for it (`✉ N`, UI §2.2).
    pub inbox: u32,
}

/// One entry in the Needs you list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedsYouItem {
    /// The agent.
    pub agent: AgentName,
    /// Its state.
    pub state: AgentState,
    /// Whether it is quiet.
    pub quiet: bool,
    /// When it entered this state (for quiet, when the silence began, D13).
    pub since: Millis,
    /// A short excerpt of what it needs.
    pub excerpt: Option<String>,
    /// The card, for a Duo approval row (P3-D25).
    pub card: Option<CardId>,
}

/// Everything the UI needs to draw a first frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The org.
    pub org: Org,
    /// Per-agent views.
    pub agents: BTreeMap<AgentName, AgentView>,
    /// Needs you, oldest first.
    pub needs_you: Vec<NeedsYouItem>,
    /// `org.toml` problem, if any.
    pub org_error: Option<OrgFileError>,
    /// D29: `settings.toml` invalid at start-up, defaults in use.
    pub settings_error: Option<OrgFileError>,
    /// Running session rows awaiting the tmux inventory (UI §4.1.2); 0 = none.
    pub reconnecting: u32,
    /// The worktrees; empty until they are listed.
    pub worktrees: Vec<WorktreeRow>,
    /// Pending cards, oldest first.
    pub cards: Vec<Card>,
    /// The last chat lines, oldest first (P3-Q5: 500).
    pub chat: Vec<ChatEntry>,
    /// Your messages not yet delivered.
    pub your_queued: Vec<MessageId>,
    /// No org exists yet: the detected CLIs, for the first-run wizard (UI §4.3).
    pub first_run: Option<Vec<(CliKind, CliPresence)>>,
    /// The org pane's saved folds and selection, when there are any (TD §5.7).
    pub view_state: Option<ViewState>,
}

/// A change the engine reports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// The whole state.
    Snapshot(Box<Snapshot>),
    /// The org changed.
    OrgChanged {
        /// The new org.
        org: Box<Org>,
        /// Per-agent problems.
        problems: BTreeMap<AgentName, String>,
    },
    /// An agent's status changed.
    AgentStatusChanged {
        /// Which agent.
        agent: AgentName,
        /// The new status.
        status: Status,
    },
    /// An agent's last reply changed.
    LastReplyChanged {
        /// Which agent.
        agent: AgentName,
        /// The new reply.
        reply: Option<String>,
    },
    /// An agent's notice changed.
    AgentNoticeChanged {
        /// Which agent.
        agent: AgentName,
        /// The new notice.
        notice: Option<String>,
    },
    /// The Needs you list changed.
    NeedsYouChanged(Vec<NeedsYouItem>),
    /// The `org.toml` problem changed.
    OrgFileError(Option<OrgFileError>),
    /// A command was refused.
    CommandRejected {
        /// Why.
        reason: String,
    },
    /// Give work was refused because the agent is busy.
    GiveWorkRefused {
        /// Which agent.
        agent: AgentName,
        /// Its state.
        state: AgentState,
        /// A delivery is already waiting on it.
        pending: bool,
    },
    /// The start-up inventory has been applied.
    Reconnected,
    /// Agents interrupted by a restart are being resumed: `done` of `total` are settled (TD §5.7).
    RestoreProgress {
        /// How many agents were queued.
        total: u32,
        /// How many have been resumed or given up on.
        done: u32,
    },
    /// The first-run org was created and saved (UI §4.3); the wizard closes.
    OrgCreated,
    /// The org was replaced from a template and saved (UI §4.8).
    OrgReplaced,
    /// A replace was refused or gave up; the old org still stands.
    OrgReplaceFailed {
        /// The agent that would not stop, when one did.
        agent: Option<AgentName>,
        /// Why, such as `squad-1 would not stop`.
        reason: String,
    },
    /// A CLI's models and efforts, or why they couldn't be listed (TD §5.2).
    ModelsListed {
        /// Which CLI.
        cli: CliKind,
        /// The list, or the reason.
        result: Result<ModelList, String>,
    },
    /// The past sessions an agent could resume.
    SessionsListed {
        /// Which agent.
        agent: AgentName,
        /// The sessions, as the catalog returned them.
        sessions: Vec<SessionInfo>,
    },
    /// An agent's past sessions couldn't be listed.
    SessionsUnreadable {
        /// Which agent.
        agent: AgentName,
        /// Why.
        reason: String,
    },
    /// A desktop alert to show.
    Alert(Alert),
    /// Desktop alerts cannot be shown.
    AlertsUnavailable,
    /// The user clicked an agent's alert.
    AlertClicked {
        /// Which agent.
        agent: AgentName,
    },
    /// Give work was not taken, so the task never started.
    GiveWorkNotTaken {
        /// Which agent.
        agent: AgentName,
        /// The task as given, so it can be offered again.
        task: String,
        /// Why.
        reason: String,
        /// Whether a question on the agent's screen held it back: it can't go in before the
        /// user answers.
        question: bool,
    },
    /// The worktrees changed.
    Worktrees(Vec<WorktreeRow>),
    /// An agent's launched CLI, worktree or pending delivery changed.
    AgentRunChanged {
        /// Which agent.
        agent: AgentName,
        /// The CLI its session was launched on, if known.
        cli: Option<CliKind>,
        /// The worktree it runs in, if any.
        worktree: Option<TaskId>,
        /// A delivery is waiting on it.
        delivery_pending: bool,
    },
    /// The answer to a tool call (`Command::Tool`).
    ToolResult {
        /// The call it answers.
        call_id: CallId,
        /// The result.
        result: ToolResult,
    },
    /// A message was queued.
    MessageQueued {
        /// Its id.
        id: MessageId,
        /// Who sent it.
        from: Sender,
        /// Who it is for.
        to: AgentName,
    },
    /// A message was delivered.
    MessageDelivered {
        /// Its id.
        id: MessageId,
    },
    /// A message was dropped and will never be delivered.
    MessageDropped {
        /// Its id.
        id: MessageId,
        /// Who sent it.
        from: Sender,
        /// Who it was for.
        to: AgentName,
        /// Its text.
        text: String,
        /// Why.
        reason: String,
    },
    /// The number of messages waiting for an agent changed.
    InboxChanged {
        /// Which agent.
        agent: AgentName,
        /// How many wait.
        waiting: u32,
    },
    /// A card was raised.
    CardRaised(Box<Card>),
    /// A card was answered.
    CardAnswered {
        /// Which card.
        card: CardId,
        /// How.
        outcome: CardOutcome,
    },
    /// A chat line.
    ChatLine(ChatEntry),
    /// Your `SendMessage` was refused.
    MessageRefused {
        /// The recipient you named.
        to: AgentName,
        /// Your text, so it can be kept.
        text: String,
        /// Why.
        reason: String,
    },
    /// Your `AssignToRole` was carried out.
    RoleAssigned {
        /// The role.
        role: RoleKey,
        /// The task.
        task: String,
        /// What happened.
        outcome: RoleOutcome,
    },
    /// Your `AssignToRole` was refused.
    AssignRefused {
        /// The role.
        role: RoleKey,
        /// The task, so it can be kept.
        task: String,
        /// Why.
        reason: String,
    },
}

/// What happened to a task given to a role.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoleOutcome {
    /// An agent took it.
    Given {
        /// Which agent.
        agent: AgentName,
        /// How.
        given: Given,
    },
    /// No agent was free; a card proposes a new one.
    Card(CardId),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::*;
    use crate::names::{AgentName, NodeName};
    use crate::org::{DuoConfig, Fields, NodeKey, Org, RoleKey};
    use crate::settings::Settings;
    use crate::status::{AgentState, Status};
    use crate::testkit::{example_org, n};
    use crate::time::Millis;

    fn status() -> Status {
        Status {
            state: AgentState::Waiting,
            quiet: false,
            quiet_since: None,
            from_screen: true,
            since: Millis(5),
            error: None,
            waiting_on: None,
        }
    }

    fn nn(s: &str) -> NodeName {
        NodeName::parse(s).unwrap()
    }

    fn all_commands() -> Vec<Command> {
        let org = Org::blank(crate::cli_kind::CliKind::Claude);
        let rk = RoleKey {
            team: Some(nn("Payments")),
            role: nn("QA"),
        };
        let team = TeamDraft {
            name: nn("T"),
            defaults: Fields::default(),
            color: None,
        };
        let role = RoleDraft {
            name: nn("R"),
            defaults: Fields::default(),
            color: None,
        };
        let agent = AgentDraft {
            name: n("a-1"),
            fields: Fields::default(),
            goal: false,
        };
        let duo: DuoConfig = org.duo.clone();
        vec![
            Command::StartAgent { agent: n("a") },
            Command::StopAgent { agent: n("a") },
            Command::GiveWork {
                agent: n("a"),
                task: "do $(it)".into(),
                run: crate::worktree::RunIn::Directory,
            },
            Command::ViewAgent { agent: n("a") },
            Command::EditOrg(OrgEdit::AddTeam(team.clone())),
            Command::EditOrg(OrgEdit::AddRole {
                team: None,
                role: role.clone(),
                agents: 2,
            }),
            Command::EditOrg(OrgEdit::AddAgent {
                role: rk.clone(),
                agent: agent.clone(),
            }),
            Command::EditOrg(OrgEdit::EditTeam {
                key: nn("T"),
                draft: team,
            }),
            Command::EditOrg(OrgEdit::EditRole {
                key: rk.clone(),
                draft: role,
            }),
            Command::EditOrg(OrgEdit::EditAgent {
                key: n("a"),
                draft: agent,
            }),
            Command::EditOrg(OrgEdit::EditOrgDefaults {
                defaults: org.defaults.clone(),
                duo,
            }),
            Command::EditOrg(OrgEdit::Delete(NodeKey::Role(rk))),
            Command::ReloadOrg,
            Command::ListSessions { agent: n("a") },
            Command::ResumeSession {
                agent: n("a"),
                session_id: "s-1".into(),
            },
            Command::UpdateSettings(Settings::default()),
            Command::EraseUsage,
            Command::EraseUsageFor {
                call_id: crate::tool::CallId(1),
            },
            Command::ReviewNow,
            Command::Shutdown,
        ]
    }

    fn item() -> NeedsYouItem {
        NeedsYouItem {
            agent: n("a"),
            state: AgentState::Waiting,
            quiet: true,
            since: Millis(9),
            excerpt: Some("ok?".into()),
            card: None,
        }
    }

    fn all_events() -> Vec<Event> {
        let err = OrgFileError {
            line: Some(3),
            message: "bad".into(),
        };
        let mut agents = BTreeMap::new();
        agents.insert(
            n("a"),
            AgentView {
                status: status(),
                last_reply: Some("r".into()),
                notice: None,
                problem: Some("p".into()),
                cli: Some(CliKind::Opencode),
                worktree: None,
                delivery_pending: false,
                inbox: 0,
            },
        );
        let snap = Snapshot {
            org: example_org(),
            agents,
            needs_you: vec![item()],
            org_error: Some(err.clone()),
            settings_error: None,
            reconnecting: 2,
            worktrees: Vec::new(),
            cards: Vec::new(),
            chat: Vec::new(),
            your_queued: Vec::new(),
            first_run: Some(vec![(
                crate::cli_kind::CliKind::Claude,
                CliPresence::Found {
                    version: "2.1.0".into(),
                },
            )]),
            view_state: Some(ViewState::default()),
        };
        let a: AgentName = n("a");
        vec![
            Event::Snapshot(Box::new(snap)),
            Event::OrgChanged {
                org: Box::new(example_org()),
                problems: BTreeMap::from([(a.clone(), "x".to_owned())]),
            },
            Event::AgentStatusChanged {
                agent: a.clone(),
                status: status(),
            },
            Event::LastReplyChanged {
                agent: a.clone(),
                reply: Some("hi".into()),
            },
            Event::AgentNoticeChanged {
                agent: a.clone(),
                notice: None,
            },
            Event::NeedsYouChanged(vec![item()]),
            Event::OrgFileError(Some(err)),
            Event::CommandRejected {
                reason: "no".into(),
            },
            Event::GiveWorkRefused {
                agent: a,
                state: AgentState::Working,
                pending: false,
            },
            Event::Reconnected,
            Event::RestoreProgress { total: 3, done: 1 },
            Event::SessionsListed {
                agent: n("a"),
                sessions: vec![crate::session_catalog::SessionInfo {
                    id: "s-1".into(),
                    title: "t".into(),
                    updated_ms: 1,
                    branch: None,
                    size_bytes: 0,
                    dir: "/r".into(),
                    worktree: None,
                    in_use_by: None,
                }],
            },
            Event::SessionsUnreadable {
                agent: n("a"),
                reason: "no".into(),
            },
        ]
    }

    #[test]
    fn new_events_round_trip_json() {
        use crate::alert::{Alert, AlertKind};
        use crate::time::Millis;
        use crate::worktree::{RunIn, TaskId, WorktreeRow, WorktreeState};
        let events = vec![
            Event::Alert(Alert {
                agent: n("a"),
                kind: AlertKind::Finished,
                title: "t".into(),
                body: "b".into(),
            }),
            Event::AlertsUnavailable,
            Event::AlertClicked { agent: n("a") },
            Event::GiveWorkNotTaken {
                agent: n("a"),
                task: "Fix the \"flaky\" test\nthen run $(it) ✓".into(),
                reason: "no sign it started".into(),
                question: false,
            },
            Event::Worktrees(vec![WorktreeRow {
                agent: n("a"),
                task: TaskId("t-1".into()),
                repo: "/r".into(),
                path: "/d/worktrees/a/t-1".into(),
                branch: "duohive/a/t-1".into(),
                created_at: Millis(1),
                created_from: "abc".into(),
                state: WorktreeState::CheckFailed("x".into()),
                checked_at: None,
                base: None,
            }]),
            Event::GiveWorkRefused {
                agent: n("a"),
                state: AgentState::Working,
                pending: true,
            },
            Event::AgentRunChanged {
                agent: n("a"),
                cli: Some(CliKind::Claude),
                worktree: Some(TaskId("t-1".into())),
                delivery_pending: true,
            },
        ];
        for e in events {
            let json = serde_json::to_string(&e).unwrap();
            assert_eq!(serde_json::from_str::<Event>(&json).unwrap(), e, "{json}");
        }
        let c = Command::GiveWork {
            agent: n("a"),
            task: "x".into(),
            run: RunIn::NewWorktree,
        };
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Command>(&json).unwrap(), c);
    }

    #[test]
    fn commands_and_events_round_trip_json() {
        for c in all_commands() {
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<Command>(&json).unwrap(), c, "{json}");
        }
        for e in all_events() {
            let json = serde_json::to_string(&e).unwrap();
            assert_eq!(serde_json::from_str::<Event>(&json).unwrap(), e, "{json}");
        }
    }
}
