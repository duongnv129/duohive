//! Test-only fixtures and fakes shared across crates.

use crate::adapter::{
    CliAdapter, CliPresence, DialogCheck, GoalSignal, HookCoverage, HookSignal, Interrupt,
    LaunchError, ModelList, ModelListError, ScreenChecks, ScreenSignal, ScreenState,
};
use crate::alert::Alert;
use crate::card::{Card, CardId};
use crate::chat::{ChatEntry, ChatKind};
use crate::cli_kind::CliKind;
use crate::goal::GoalRow;
use crate::hook::HookMessage;
use crate::inbox::{Message, MessageId, MessageStatus};
use crate::inherit::expand_home;
use crate::launch::{Key, LaunchCommand, LaunchSpec, Token, WindowId};
use crate::names::{AgentName, NodeName};
use crate::org::{AgentDef, Fields, Org, Role, Team};
use crate::ports::{
    CheckWorktree, Clock, CreateWorktree, Git, Ids, Notifier, OrgFileError, PaneView,
    QueuedToolCall, RemoveWorktree, Runtime, SessionRow, Store, StoreError,
};
use crate::restore::ViewState;
use crate::session_catalog::{CatalogError, SessionCatalog, SessionInfo};
use crate::settings::Settings;
use crate::status::WaitingOn;
use crate::time::Millis;
use crate::usage::{Feature, Outcome, RetentionLimits, TaskRow, UsageRows};
use crate::validate::{DirEntry, DirProbe, DirStatus};
use crate::view::{PaneChunk, PaneInput, PaneSize, PaneStream, StreamId, ViewError};
use crate::worktree::{TaskId, WorktreeRow};
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Parses an agent name, panicking on invalid input.
pub fn n(s: &str) -> AgentName {
    AgentName::parse(s).unwrap()
}

fn agent(name: &str) -> AgentDef {
    AgentDef {
        name: n(name),
        fields: Fields::default(),
        goal: false,
    }
}

fn role(name: &str, agents: &[&str]) -> Role {
    Role {
        name: NodeName::parse(name).unwrap(),
        defaults: Fields::default(),
        agents: agents.iter().map(|a| agent(a)).collect(),
        color: None,
    }
}

/// The PRD's example org: Payments (Backend, QA) plus a root Generalist role.
pub fn example_org() -> Org {
    let mut org = Org::blank(CliKind::Claude);
    org.teams = vec![Team {
        name: NodeName::parse("Payments").unwrap(),
        defaults: Fields::default(),
        roles: vec![
            role("Backend", &["auth-service", "billing-api"]),
            role("QA", &["pay-qa"]),
        ],
        color: None,
    }];
    org.roles = vec![role("Generalist", &["squad-1", "squad-2", "squad-3"])];
    org
}

/// A [`DirProbe`] with canned answers (a path not listed is `Found`) and a
/// count of probe calls.
pub struct FakeDirs(
    pub HashMap<PathBuf, DirStatus>,
    pub Arc<AtomicUsize>,
    pub HashMap<PathBuf, Vec<DirEntry>>,
);

impl FakeDirs {
    /// Fake with these statuses, no folder listings and no calls yet.
    pub fn new(statuses: HashMap<PathBuf, DirStatus>) -> Self {
        Self(statuses, Arc::new(AtomicUsize::new(0)), HashMap::new())
    }

    /// With `names` (`(name, is_git)`) as the folders inside `parent`.
    #[must_use]
    pub fn with_listing(mut self, parent: impl Into<PathBuf>, names: &[(&str, bool)]) -> Self {
        let entries = names
            .iter()
            .map(|&(name, is_git)| DirEntry {
                name: name.to_owned(),
                is_git,
            })
            .collect();
        self.2.insert(parent.into(), entries);
        self
    }
}

impl DirProbe for FakeDirs {
    fn probe(&self, dir: &Path) -> DirStatus {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.get(dir).copied().unwrap_or(DirStatus::Found)
    }

    fn list(&self, parent: &Path, prefix: &str) -> Vec<DirEntry> {
        let needle = prefix.to_lowercase();
        let mut found: Vec<DirEntry> = self
            .2
            .get(parent)
            .into_iter()
            .flatten()
            .filter(|e| e.name.to_lowercase().starts_with(&needle))
            .cloned()
            .collect();
        found.sort_by_cached_key(|e| e.name.to_lowercase());
        found
    }
}

/// A clock the test moves by hand; clones share the same time.
#[derive(Clone, Debug)]
pub struct FakeClock(Arc<AtomicU64>);

impl FakeClock {
    /// A clock showing `start`.
    pub fn new(start: Millis) -> Self {
        Self(Arc::new(AtomicU64::new(start.0)))
    }

    /// Moves time forward.
    pub fn advance(&self, by: Duration) {
        let ms = u64::try_from(by.as_millis()).unwrap_or(u64::MAX);
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Millis {
        Millis(self.0.load(Ordering::SeqCst))
    }
}

/// A clock that follows tokio's clock from `start`, so paused-time tests move it.
#[derive(Clone, Debug)]
pub struct TokioClock {
    start: Millis,
    origin: tokio::time::Instant,
}

impl TokioClock {
    /// A clock showing `start` now.
    pub fn new(start: Millis) -> Self {
        Self {
            start,
            origin: tokio::time::Instant::now(),
        }
    }
}

impl Clock for TokioClock {
    fn now(&self) -> Millis {
        self.start + self.origin.elapsed()
    }
}

/// Tokens `tok-1`, `tok-2`, and so on; boundaries `b00000000001`, `b00000000002`, ….
#[derive(Debug, Default)]
pub struct FakeIds {
    issued: u64,
    boundaries: u64,
}

impl Ids for FakeIds {
    fn new_token(&mut self) -> Token {
        self.issued += 1;
        Token(format!("tok-{}", self.issued))
    }
    fn boundary(&mut self) -> String {
        self.boundaries += 1;
        format!("b{:011x}", self.boundaries)
    }
}

/// One call made on a [`FakeRuntime`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeCall {
    /// `start`.
    Start(AgentName, LaunchCommand),
    /// `stop`.
    Stop(AgentName, Vec<Key>, Duration),
    /// `kill`.
    Kill(AgentName, WindowId),
    /// `paste`: agent, before keys, text, submit keys.
    Paste(AgentName, Vec<Key>, String, Vec<Key>),
    /// `interrupt_and_paste`: agent, interrupt, text, submit keys.
    InterruptPaste(AgentName, Interrupt, String, Vec<Key>),
    /// `capture`.
    Capture(AgentName),
    /// `inventory`.
    Inventory,
}

/// A [`Runtime`] that records its calls.
#[derive(Clone, Debug, Default)]
pub struct FakeRuntime {
    /// Calls so far, oldest first.
    pub calls: Arc<Mutex<Vec<RuntimeCall>>>,
    /// The screen checks of each paste, oldest first.
    pub paste_checks: Arc<Mutex<Vec<ScreenChecks>>>,
    /// The question check of each `stop`, oldest first.
    pub stop_checks: Arc<Mutex<Vec<Option<DialogCheck>>>>,
}

impl FakeRuntime {
    fn record(&self, call: RuntimeCall) {
        self.calls.lock().unwrap().push(call);
    }
}

impl Runtime for FakeRuntime {
    fn start(&mut self, agent: &AgentName, cmd: LaunchCommand) {
        self.record(RuntimeCall::Start(agent.clone(), cmd));
    }
    fn stop(
        &mut self,
        agent: &AgentName,
        quit: Vec<Key>,
        question: Option<DialogCheck>,
        grace: Duration,
    ) {
        self.stop_checks.lock().unwrap().push(question);
        self.record(RuntimeCall::Stop(agent.clone(), quit, grace));
    }
    fn kill(&mut self, agent: &AgentName, window: &WindowId) {
        self.record(RuntimeCall::Kill(agent.clone(), window.clone()));
    }
    fn paste(
        &mut self,
        agent: &AgentName,
        before: Vec<Key>,
        checks: ScreenChecks,
        text: String,
        submit: Vec<Key>,
    ) {
        self.paste_checks.lock().unwrap().push(checks);
        self.record(RuntimeCall::Paste(agent.clone(), before, text, submit));
    }
    fn interrupt_and_paste(
        &mut self,
        agent: &AgentName,
        interrupt: Interrupt,
        checks: ScreenChecks,
        text: String,
        submit: Vec<Key>,
    ) {
        self.paste_checks.lock().unwrap().push(checks);
        self.record(RuntimeCall::InterruptPaste(
            agent.clone(),
            interrupt,
            text,
            submit,
        ));
    }
    fn capture(&mut self, agent: &AgentName) {
        self.record(RuntimeCall::Capture(agent.clone()));
    }
    fn inventory(&mut self) {
        self.record(RuntimeCall::Inventory);
    }
}

/// What a [`FakeStore`] holds; read and steer it through [`FakeStore::state`].
#[derive(Debug)]
pub struct FakeStoreState {
    /// What `load_org` returns.
    pub org_result: Result<Option<Org>, OrgFileError>,
    /// What `last_good_org` returns.
    pub last_good: Option<Org>,
    /// Makes the next save (org, settings or session) fail, once.
    pub fail_next_save: bool,
    /// Every org saved, oldest first.
    pub saved_orgs: Vec<Org>,
    /// Every org replaced, oldest first.
    pub replaced_orgs: Vec<Org>,
    /// Makes the next `replace_org` fail, once.
    pub fail_replace: bool,
    /// Every `mark_last_good` call that succeeded, oldest first.
    pub marked_last_good: Vec<Org>,
    /// Every settings value saved, oldest first.
    pub saved_settings: Vec<Settings>,
    /// Session rows by agent.
    pub sessions: BTreeMap<AgentName, SessionRow>,
    /// Every `delete_session` call, oldest first.
    pub deleted_sessions: Vec<AgentName>,
    /// Worktree rows by agent and task.
    pub worktrees: BTreeMap<(AgentName, TaskId), WorktreeRow>,
    /// Goals by agent.
    pub goals: BTreeMap<AgentName, GoalRow>,
    /// Queued hooks, oldest first.
    pub pending: Vec<HookMessage>,
    /// Tool calls queued while closed, oldest first.
    pub queued_tool_calls: Vec<QueuedToolCall>,
    /// Messages by id.
    pub messages: BTreeMap<MessageId, Message>,
    /// Chat entries, oldest first.
    pub chat: Vec<ChatEntry>,
    /// Cards by id.
    pub cards: BTreeMap<CardId, Card>,
    /// The saved org-pane view state.
    pub view_state: Option<ViewState>,
    /// Recorded task rows by id.
    pub tasks: BTreeMap<u64, TaskRow>,
    /// Prompt version texts by hash.
    pub prompt_versions: BTreeMap<String, String>,
    /// Counters by UTC day and feature.
    pub counters: BTreeMap<(i64, Feature), u32>,
    /// Every `rotate_usage` call's `now`, oldest first.
    pub rotations: Vec<Millis>,
    /// How many times `erase_usage` ran.
    pub erased: u32,
    /// Makes the next usage write fail, once.
    pub fail_next_usage_write: bool,
}

impl Default for FakeStoreState {
    fn default() -> Self {
        Self {
            org_result: Ok(None),
            last_good: None,
            fail_next_save: false,
            saved_orgs: Vec::new(),
            replaced_orgs: Vec::new(),
            fail_replace: false,
            marked_last_good: Vec::new(),
            saved_settings: Vec::new(),
            view_state: None,
            sessions: BTreeMap::new(),
            deleted_sessions: Vec::new(),
            worktrees: BTreeMap::new(),
            goals: BTreeMap::new(),
            pending: Vec::new(),
            queued_tool_calls: Vec::new(),
            messages: BTreeMap::new(),
            chat: Vec::new(),
            cards: BTreeMap::new(),
            tasks: BTreeMap::new(),
            prompt_versions: BTreeMap::new(),
            counters: BTreeMap::new(),
            rotations: Vec::new(),
            erased: 0,
            fail_next_usage_write: false,
        }
    }
}

/// An in-memory [`Store`]; clones share one state, so a test keeps a handle
/// after boxing the store into the engine.
#[derive(Clone, Debug, Default)]
pub struct FakeStore {
    /// The shared state.
    pub state: Arc<Mutex<FakeStoreState>>,
}

impl FakeStore {
    fn check_usage_write(st: &mut FakeStoreState) -> Result<(), StoreError> {
        if std::mem::take(&mut st.fail_next_usage_write) {
            return Err(StoreError("disk full".to_owned()));
        }
        Ok(())
    }

    fn check_save(st: &mut FakeStoreState) -> Result<(), StoreError> {
        if std::mem::take(&mut st.fail_next_save) {
            return Err(StoreError("disk full".to_owned()));
        }
        Ok(())
    }
}

impl Store for FakeStore {
    fn load_org(&mut self) -> Result<Option<Org>, OrgFileError> {
        self.state.lock().unwrap().org_result.clone()
    }
    fn last_good_org(&mut self) -> Option<Org> {
        self.state.lock().unwrap().last_good.clone()
    }
    fn save_org(&mut self, org: &Org) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.saved_orgs.push(org.clone());
        st.last_good = Some(org.clone());
        st.org_result = Ok(Some(org.clone()));
        Ok(())
    }
    fn replace_org(&mut self, org: &Org, _now: Millis) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        if std::mem::take(&mut st.fail_replace) {
            return Err(StoreError("disk full".to_owned()));
        }
        st.replaced_orgs.push(org.clone());
        st.last_good = Some(org.clone());
        st.org_result = Ok(Some(org.clone()));
        Ok(())
    }
    fn mark_last_good(&mut self, org: &Org) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.marked_last_good.push(org.clone());
        st.last_good = Some(org.clone());
        Ok(())
    }
    fn save_settings(&mut self, s: &Settings) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.saved_settings.push(s.clone());
        Ok(())
    }
    fn load_view_state(&mut self) -> Result<Option<ViewState>, StoreError> {
        Ok(self.state.lock().unwrap().view_state.clone())
    }
    fn save_view_state(&mut self, v: &ViewState) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.view_state = Some(v.clone());
        Ok(())
    }
    fn load_sessions(&mut self) -> Result<Vec<SessionRow>, StoreError> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .sessions
            .values()
            .cloned()
            .collect())
    }
    fn save_session(&mut self, row: &SessionRow) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.sessions.insert(row.agent.clone(), row.clone());
        Ok(())
    }
    fn delete_session(&mut self, agent: &AgentName) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        st.sessions.remove(agent);
        st.deleted_sessions.push(agent.clone());
        Ok(())
    }
    fn load_goals(&mut self) -> Result<Vec<GoalRow>, StoreError> {
        Ok(self.state.lock().unwrap().goals.values().cloned().collect())
    }
    fn save_goal(&mut self, row: &GoalRow) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.goals.insert(row.agent.clone(), row.clone());
        Ok(())
    }
    fn delete_goal(&mut self, agent: &AgentName) -> Result<(), StoreError> {
        self.state.lock().unwrap().goals.remove(agent);
        Ok(())
    }
    fn load_worktrees(&mut self) -> Result<Vec<WorktreeRow>, StoreError> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .worktrees
            .values()
            .cloned()
            .collect())
    }
    fn save_worktree(&mut self, row: &WorktreeRow) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.worktrees
            .insert((row.agent.clone(), row.task.clone()), row.clone());
        Ok(())
    }
    fn delete_worktree(&mut self, agent: &AgentName, task: &TaskId) -> Result<(), StoreError> {
        self.state
            .lock()
            .unwrap()
            .worktrees
            .remove(&(agent.clone(), task.clone()));
        Ok(())
    }
    fn take_pending_hooks(&mut self) -> Result<Vec<HookMessage>, StoreError> {
        Ok(std::mem::take(&mut self.state.lock().unwrap().pending))
    }
    fn queue_pending_hook(&mut self, msg: &HookMessage, _at: Millis) -> Result<(), StoreError> {
        self.state.lock().unwrap().pending.push(msg.clone());
        Ok(())
    }

    fn take_queued_tool_calls(&mut self) -> Result<Vec<QueuedToolCall>, StoreError> {
        Ok(std::mem::take(
            &mut self.state.lock().unwrap().queued_tool_calls,
        ))
    }

    fn load_messages(&mut self, since: Millis) -> Result<Vec<Message>, StoreError> {
        let st = self.state.lock().unwrap();
        let newest = st.messages.keys().next_back().copied();
        Ok(st
            .messages
            .values()
            .filter(|m| {
                matches!(
                    m.status,
                    MessageStatus::Queued | MessageStatus::Pasting | MessageStatus::Delivered
                ) || m.queued_at >= since
                    || Some(m.id) == newest
            })
            .cloned()
            .collect())
    }

    fn find_message(&mut self, id: MessageId) -> Result<Option<Message>, StoreError> {
        Ok(self.state.lock().unwrap().messages.get(&id).cloned())
    }

    fn save_message(&mut self, m: &Message) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.messages.insert(m.id, m.clone());
        Ok(())
    }

    fn load_chat(&mut self, last: usize) -> Result<Vec<ChatEntry>, StoreError> {
        let st = self.state.lock().unwrap();
        Ok(st.chat[st.chat.len().saturating_sub(last)..].to_vec())
    }

    fn save_chat(&mut self, entry: &ChatEntry) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        if entry.kind != ChatKind::Note {
            st.chat.push(entry.clone());
        }
        Ok(())
    }

    fn load_cards(&mut self) -> Result<Vec<Card>, StoreError> {
        let st = self.state.lock().unwrap();
        let newest = st.cards.keys().next_back().copied();
        Ok(st
            .cards
            .values()
            .filter(|c| c.answer.is_none() || Some(c.id) == newest)
            .cloned()
            .collect())
    }

    fn save_card(&mut self, card: &Card) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_save(&mut st)?;
        st.cards.insert(card.id, card.clone());
        Ok(())
    }

    fn save_task(&mut self, row: &TaskRow) -> Result<u64, StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_usage_write(&mut st)?;
        let id = if row.id == 0 {
            st.tasks.keys().next_back().map_or(1, |last| last + 1)
        } else {
            row.id
        };
        st.tasks.insert(id, TaskRow { id, ..row.clone() });
        Ok(id)
    }

    fn load_open_tasks(&mut self) -> Result<Vec<TaskRow>, StoreError> {
        let st = self.state.lock().unwrap();
        Ok(st
            .tasks
            .values()
            .filter(|t| t.outcome == Outcome::Open)
            .cloned()
            .collect())
    }

    fn save_prompt_version(
        &mut self,
        hash: &str,
        text: &str,
        _at: Millis,
    ) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_usage_write(&mut st)?;
        st.prompt_versions
            .entry(hash.to_owned())
            .or_insert_with(|| text.to_owned());
        Ok(())
    }

    fn add_counters(&mut self, day: i64, counts: &[(Feature, u32)]) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_usage_write(&mut st)?;
        for (feature, n) in counts {
            *st.counters.entry((day, *feature)).or_insert(0) += n;
        }
        Ok(())
    }

    fn load_usage(&mut self, since: Option<Millis>) -> Result<UsageRows, StoreError> {
        let st = self.state.lock().unwrap();
        let raw = st
            .tasks
            .values()
            .filter(|t| since.is_none_or(|s| t.started_at >= s))
            .cloned()
            .collect();
        let mut totals: BTreeMap<Feature, u32> = BTreeMap::new();
        for ((_, feature), n) in &st.counters {
            *totals.entry(*feature).or_insert(0) += n;
        }
        Ok(UsageRows {
            raw,
            counters: totals.into_iter().collect(),
            ..UsageRows::default()
        })
    }

    fn review_answers(&mut self) -> Result<Vec<Millis>, StoreError> {
        let st = self.state.lock().unwrap();
        Ok(st
            .cards
            .values()
            .filter(|c| c.source == crate::card::CardSource::Review)
            .filter_map(|c| c.answer.as_ref().map(|(_, at)| *at))
            .collect())
    }

    fn count_finished_since(&mut self, at: Millis) -> Result<u32, StoreError> {
        let st = self.state.lock().unwrap();
        let n = st
            .tasks
            .values()
            .filter(|t| t.outcome == crate::usage::Outcome::Finished)
            .filter(|t| t.ended_at.is_some_and(|ended| ended >= at))
            .count();
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    fn count_tasks(&mut self) -> Result<usize, StoreError> {
        Ok(self.state.lock().unwrap().tasks.len())
    }

    fn rotate_usage(&mut self, now: Millis, _limits: &RetentionLimits) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_usage_write(&mut st)?;
        st.rotations.push(now);
        Ok(())
    }

    fn erase_usage(&mut self) -> Result<(), StoreError> {
        let mut st = self.state.lock().unwrap();
        Self::check_usage_write(&mut st)?;
        st.tasks.clear();
        st.prompt_versions.clear();
        st.counters.clear();
        st.erased += 1;
        Ok(())
    }

    fn usage_size_bytes(&mut self) -> Result<u64, StoreError> {
        Ok(0)
    }
}

/// A scriptable [`CliAdapter`].
#[derive(Clone, Debug)]
pub struct StubAdapter {
    /// Which CLI it stands in for.
    pub kind: CliKind,
    /// What `coverage()` returns.
    pub coverage: HookCoverage,
    /// What `detect()` returns.
    pub presence: CliPresence,
    /// What `startup_prompts()` returns.
    pub startup_prompts: bool,
    /// Every spec `launch` received, oldest first; shared by clones.
    pub launches: Arc<Mutex<Vec<LaunchSpec>>>,
    /// What `enrich_hook` does; `None` leaves the payload alone.
    pub enrich: Option<fn(&str, &mut serde_json::Value)>,
    /// When set, `launch` fails with this text (after recording the spec).
    pub launch_error: Option<String>,
    /// What `before_paste_keys()` returns.
    pub before_paste: Vec<Key>,
    /// What `dialog_check()` returns.
    pub dialog: Option<DialogCheck>,
    /// What `question_check()` returns.
    pub question: Option<DialogCheck>,
    /// What `list_models()` returns.
    pub models: Result<ModelList, ModelListError>,
    /// How many times `list_models` ran; shared by clones.
    pub list_calls: Arc<Mutex<u32>>,
}

impl StubAdapter {
    /// Complete coverage, found at 2.1.0, no start-up prompts.
    pub fn new(kind: CliKind) -> Self {
        Self {
            kind,
            coverage: HookCoverage {
                ready: true,
                busy: true,
                needs_input: true,
                turn_end: true,
                session_end: true,
                last_reply: true,
            },
            presence: CliPresence::Found {
                version: "2.1.0".to_owned(),
            },
            startup_prompts: false,
            launches: Arc::new(Mutex::new(Vec::new())),
            enrich: None,
            launch_error: None,
            before_paste: Vec::new(),
            dialog: None,
            question: None,
            models: Err(ModelListError::Unsupported),
            list_calls: Arc::new(Mutex::new(0)),
        }
    }

    /// Makes `list_models` return `result`.
    pub fn with_models(mut self, result: Result<ModelList, ModelListError>) -> Self {
        self.models = result;
        self
    }

    /// Sets what `enrich_hook` does.
    pub fn with_enrich(mut self, f: fn(&str, &mut serde_json::Value)) -> Self {
        self.enrich = Some(f);
        self
    }

    /// Makes `launch` fail with `reason`.
    pub fn with_launch_error(mut self, reason: &str) -> Self {
        self.launch_error = Some(reason.to_owned());
        self
    }
}

/// `active`, `paused`, `met`, `cleared`, or `ended <reason>`.
fn stub_goal(text: &str) -> Option<GoalSignal> {
    match text.trim() {
        "active" => Some(GoalSignal::Active),
        "paused" => Some(GoalSignal::Paused),
        "met" => Some(GoalSignal::Met),
        "cleared" => Some(GoalSignal::Cleared),
        other => other
            .strip_prefix("ended ")
            .map(|reason| GoalSignal::Ended {
                reason: reason.to_owned(),
            }),
    }
}

impl CliAdapter for StubAdapter {
    fn list_models(&self) -> Result<ModelList, ModelListError> {
        *self.list_calls.lock().unwrap() += 1;
        self.models.clone()
    }
    fn kind(&self) -> CliKind {
        self.kind
    }
    fn detect(&self) -> CliPresence {
        self.presence.clone()
    }
    fn tested_versions(&self) -> &'static [&'static str] {
        &["2.1"]
    }
    fn coverage(&self) -> HookCoverage {
        self.coverage
    }
    fn launch(&self, spec: &LaunchSpec) -> Result<LaunchCommand, LaunchError> {
        let args = spec
            .task
            .iter()
            .flat_map(|t| ["--task".to_owned(), t.clone()])
            .collect();
        self.launches.lock().unwrap().push(spec.clone());
        if let Some(reason) = &self.launch_error {
            return Err(LaunchError::Invalid(reason.clone()));
        }
        // As `launch_cwd` does: the spec's own `cwd` (a new worktree) first.
        let cwd = spec.cwd.clone().unwrap_or_else(|| {
            spec.agent
                .directory
                .as_deref()
                .map_or_else(|| spec.home.clone(), |d| expand_home(d, &spec.home))
        });
        Ok(LaunchCommand {
            program: self.kind.binary().to_owned(),
            args,
            env: Vec::new(),
            cwd,
            files: Vec::new(),
        })
    }
    /// Any event whose payload has a string `goal`, as [`stub_goal`] reads it.
    fn goal_signal(&self, _event: &str, payload: &serde_json::Value) -> Option<GoalSignal> {
        payload["goal"].as_str().and_then(stub_goal)
    }
    /// Any event whose payload has a string `session_id`.
    fn cli_session_id(&self, _event: &str, payload: &serde_json::Value) -> Option<String> {
        payload["session_id"].as_str().map(str::to_owned)
    }
    fn parse_hook(&self, event: &str, payload: &serde_json::Value) -> Option<HookSignal> {
        match event {
            "session-start" => Some(HookSignal::Ready),
            "busy" => Some(HookSignal::Busy),
            "needs-input" => Some(HookSignal::NeedsInput {
                prompt: payload["prompt"].as_str().map(str::to_owned),
            }),
            "turn-end" => Some(HookSignal::TurnEnded {
                last_reply: payload["last_reply"].as_str().map(str::to_owned),
            }),
            "turn-failed" => Some(HookSignal::TurnFailed {
                reason: payload["reason"]
                    .as_str()
                    .unwrap_or("turn failed")
                    .to_owned(),
            }),
            "session-end" => Some(HookSignal::SessionEnded),
            _ => None,
        }
    }
    /// The last non-blank line names the state (`BUSY`, `ASK`, `REST`, or `TRUST`
    /// for a trust dialog); at rest, the non-blank line above it is the last reply.
    /// A `GOAL <word>` line anywhere is the goal, as [`stub_goal`] reads it.
    fn read_screen(&self, screen: &str) -> ScreenSignal {
        let goal = screen
            .lines()
            .rev()
            .find_map(|l| l.trim().strip_prefix("GOAL "))
            .and_then(stub_goal);
        let mut lines = screen
            .lines()
            .rev()
            .filter(|l| !l.trim().is_empty() && !l.trim().starts_with("GOAL "));
        let last = lines.next().map(str::trim_end);
        let waiting_on = (last == Some("TRUST")).then_some(WaitingOn::TrustFolder);
        let state = match last {
            Some("BUSY") => Some(ScreenState::Busy),
            Some("ASK" | "TRUST") => Some(ScreenState::NeedsInput),
            Some("REST") => Some(ScreenState::AtRest),
            _ => None,
        };
        let last_reply = match state {
            Some(ScreenState::AtRest) => lines.next().map(|l| l.trim().to_owned()),
            _ => None,
        };
        ScreenSignal {
            state,
            last_reply,
            waiting_on,
            goal,
        }
    }
    fn quit_keys(&self) -> Vec<Key> {
        vec![Key::Text("/exit".to_owned()), Key::Enter]
    }
    fn submit_keys(&self) -> Vec<Key> {
        vec![Key::Enter]
    }
    fn before_paste_keys(&self) -> Vec<Key> {
        self.before_paste.clone()
    }
    fn dialog_check(&self) -> Option<DialogCheck> {
        self.dialog
    }
    fn question_check(&self) -> Option<DialogCheck> {
        self.question
    }
    fn startup_prompts(&self) -> bool {
        self.startup_prompts
    }
    fn enrich_hook(&self, event: &str, payload: &mut serde_json::Value) {
        if let Some(f) = self.enrich {
            f(event, payload);
        }
    }
}

/// One call made on a [`FakePaneView`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaneCall {
    /// `open`.
    Open(AgentName, PaneSize),
    /// `resize`.
    Resize(StreamId, PaneSize),
    /// `send`.
    Send(StreamId, PaneInput),
    /// `scrollback`.
    Scrollback(StreamId, u16),
}

#[derive(Debug, Default)]
struct FakePaneState {
    calls: Vec<PaneCall>,
    next_id: u64,
    streams: HashMap<StreamId, tokio::sync::mpsc::Sender<PaneChunk>>,
    scrollback: Vec<u8>,
    not_ready: bool,
    open_fails: bool,
}

/// Chunks a [`FakePaneView`] stream holds before a push is dropped.
const FAKE_STREAM_CAPACITY: usize = 256;

/// A [`PaneView`] that records its calls; the test pushes chunks and closes streams.
/// Clones share the same state.
#[derive(Clone, Debug, Default)]
pub struct FakePaneView {
    state: Arc<Mutex<FakePaneState>>,
}

impl FakePaneView {
    /// Calls so far, oldest first.
    pub fn calls(&self) -> Vec<PaneCall> {
        self.state.lock().unwrap().calls.clone()
    }

    /// What later `ready` calls answer (`true` until set).
    pub fn set_ready(&self, ready: bool) {
        self.state.lock().unwrap().not_ready = !ready;
    }

    /// Whether later `open` calls fail (`true`) or succeed (`false`, the default).
    pub fn set_open_fails(&self, fails: bool) {
        self.state.lock().unwrap().open_fails = fails;
    }

    /// What every later `scrollback` answers.
    pub fn set_scrollback(&self, bytes: Vec<u8>) {
        self.state.lock().unwrap().scrollback = bytes;
    }

    /// Delivers `chunk` on `stream`; dropped when the stream is closed or full.
    pub fn push(&self, stream: StreamId, chunk: PaneChunk) {
        let st = self.state.lock().unwrap();
        if let Some(tx) = st.streams.get(&stream) {
            tx.try_send(chunk).ok();
        }
    }

    /// Whether `stream` is open and its receiver is still held (the viewer hasn't dropped it).
    pub fn receiving(&self, stream: StreamId) -> bool {
        let st = self.state.lock().unwrap();
        st.streams.get(&stream).is_some_and(|tx| !tx.is_closed())
    }

    /// Ends `stream` with a `Closed` chunk; later calls on it fail with `Closed`.
    pub fn close(&self, stream: StreamId, reason: &str) {
        let tx = self.state.lock().unwrap().streams.remove(&stream);
        if let Some(tx) = tx {
            tx.try_send(PaneChunk::Closed {
                reason: reason.to_owned(),
            })
            .ok();
        }
    }

    fn live(&self, stream: StreamId, call: PaneCall) -> Result<(), ViewError> {
        let mut st = self.state.lock().unwrap();
        st.calls.push(call);
        if st.streams.contains_key(&stream) {
            Ok(())
        } else {
            Err(ViewError::Closed)
        }
    }
}

impl PaneView for FakePaneView {
    fn open(&self, agent: &AgentName, size: PaneSize) -> Result<PaneStream, ViewError> {
        let mut st = self.state.lock().unwrap();
        st.calls.push(PaneCall::Open(agent.clone(), size));
        if st.open_fails {
            return Err(ViewError::Closed);
        }
        for (_, tx) in st.streams.drain() {
            tx.try_send(PaneChunk::Closed {
                reason: "another stream opened".to_owned(),
            })
            .ok();
        }
        st.next_id += 1;
        let id = StreamId(st.next_id);
        let (tx, rx) = tokio::sync::mpsc::channel(FAKE_STREAM_CAPACITY);
        st.streams.insert(id, tx);
        Ok(PaneStream { id, rx })
    }

    fn resize(&self, stream: StreamId, size: PaneSize) -> Result<(), ViewError> {
        self.live(stream, PaneCall::Resize(stream, size))
    }

    fn send(&self, stream: StreamId, input: PaneInput) -> Result<(), ViewError> {
        self.live(stream, PaneCall::Send(stream, input))
    }

    fn scrollback(
        &self,
        stream: StreamId,
        lines: u16,
    ) -> Result<tokio::sync::oneshot::Receiver<Vec<u8>>, ViewError> {
        self.live(stream, PaneCall::Scrollback(stream, lines))?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        tx.send(self.state.lock().unwrap().scrollback.clone()).ok();
        Ok(rx)
    }

    fn ready(&self) -> bool {
        !self.state.lock().unwrap().not_ready
    }
}

/// A [`Notifier`] that records its alerts.
#[derive(Clone, Debug)]
pub struct FakeNotifier {
    available: bool,
    /// Alerts shown so far, oldest first.
    pub alerts: Arc<Mutex<Vec<Alert>>>,
}

impl FakeNotifier {
    /// A notifier that reports `available`.
    pub fn new(available: bool) -> Self {
        Self {
            available,
            alerts: Arc::default(),
        }
    }
}

impl Notifier for FakeNotifier {
    fn available(&self) -> bool {
        self.available
    }
    fn notify(&mut self, alert: &Alert) {
        self.alerts.lock().unwrap().push(alert.clone());
    }
}

/// One call made on a [`FakeGit`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitCall {
    /// `create`.
    Create(CreateWorktree),
    /// `check`.
    Check(CheckWorktree),
    /// `remove`.
    Remove(RemoveWorktree),
}

/// A [`Git`] that records its calls; the test answers each with a `GitEvent` input.
#[derive(Clone, Debug, Default)]
pub struct FakeGit {
    /// Calls so far, oldest first.
    pub calls: Arc<Mutex<Vec<GitCall>>>,
}

impl Git for FakeGit {
    fn create(&mut self, req: CreateWorktree) {
        self.calls.lock().unwrap().push(GitCall::Create(req));
    }
    fn check(&mut self, req: CheckWorktree) {
        self.calls.lock().unwrap().push(GitCall::Check(req));
    }
    fn remove(&mut self, req: RemoveWorktree) {
        self.calls.lock().unwrap().push(GitCall::Remove(req));
    }
}

/// One request made on a [`FakeSessionCatalog`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRequest {
    /// Who asked.
    pub agent: AgentName,
    /// Which CLI.
    pub cli: CliKind,
    /// The directories asked about.
    pub dirs: Vec<(PathBuf, Option<TaskId>)>,
}

/// A [`SessionCatalog`] that records its requests; the test answers each with an
/// `Input::SessionsListed`. `result` is the canned answer a test can replay.
#[derive(Clone, Debug)]
pub struct FakeSessionCatalog {
    /// Requests so far, oldest first.
    pub requests: Arc<Mutex<Vec<SessionRequest>>>,
    /// The canned answer to replay.
    pub result: Result<Vec<SessionInfo>, CatalogError>,
}

impl Default for FakeSessionCatalog {
    fn default() -> Self {
        FakeSessionCatalog {
            requests: Arc::default(),
            result: Ok(Vec::new()),
        }
    }
}

impl FakeSessionCatalog {
    /// The `Input` that answers `agent`'s request with the canned result.
    pub fn answer(&self, agent: &AgentName) -> crate::engine::Input {
        crate::engine::Input::SessionsListed {
            agent: agent.clone(),
            result: self.result.clone(),
        }
    }
}

impl SessionCatalog for FakeSessionCatalog {
    fn request(&mut self, agent: &AgentName, cli: CliKind, dirs: Vec<(PathBuf, Option<TaskId>)>) {
        self.requests.lock().unwrap().push(SessionRequest {
            agent: agent.clone(),
            cli,
            dirs,
        });
    }
}

/// P3-D27's example `change` objects and what each parses to.
#[expect(clippy::too_many_lines, reason = "one example per change shape")]
pub fn change_examples() -> Vec<(serde_json::Value, crate::command::OrgEdit)> {
    use crate::command::{AgentDraft, MoveTarget, OrgEdit, RoleDraft, TeamDraft};
    use crate::org::{NodeKey, RoleKey};
    use serde_json::json;
    let node = |s: &str| NodeName::parse(s).unwrap();
    let agent = |s: &str| AgentName::parse(s).unwrap();
    let role_key = |team: Option<&str>, role: &str| RoleKey {
        team: team.map(node),
        role: node(role),
    };
    let web_fields = Fields {
        directory: Some("~/code/web".to_owned()),
        ..Fields::default()
    };
    let claude = Fields {
        cli: Some(crate::cli_kind::CliKind::Claude),
        ..Fields::default()
    };
    vec![
        (
            json!({"op": "add_team", "name": "Growth", "fields": {}}),
            OrgEdit::AddTeam(TeamDraft {
                name: node("Growth"),
                defaults: Fields::default(),
                color: None,
            }),
        ),
        (
            json!({"op": "add_role", "team": "Payments", "name": "Frontend",
                   "fields": {"directory": "~/code/web"}, "agents": 1}),
            OrgEdit::AddRole {
                team: Some(node("Payments")),
                role: RoleDraft {
                    name: node("Frontend"),
                    defaults: web_fields,
                    color: None,
                },
                agents: 1,
            },
        ),
        (
            json!({"op": "add_agent", "role": {"team": "Payments", "role": "Frontend"},
                   "name": "pay-web", "fields": {"cli": "claude"}}),
            OrgEdit::AddAgent {
                role: role_key(Some("Payments"), "Frontend"),
                agent: AgentDraft {
                    name: agent("pay-web"),
                    fields: claude.clone(),
                    goal: false,
                },
            },
        ),
        (
            json!({"op": "edit_team", "team": "Growth", "name": "Growth", "fields": {}}),
            OrgEdit::EditTeam {
                key: node("Growth"),
                draft: TeamDraft {
                    name: node("Growth"),
                    defaults: Fields::default(),
                    color: None,
                },
            },
        ),
        (
            json!({"op": "edit_role", "role": {"team": null, "role": "Generalist"},
                   "name": "Generalist", "fields": {"worktree": true}}),
            OrgEdit::EditRole {
                key: role_key(None, "Generalist"),
                draft: RoleDraft {
                    name: node("Generalist"),
                    defaults: Fields {
                        worktree: Some(true),
                        ..Fields::default()
                    },
                    color: None,
                },
            },
        ),
        (
            json!({"op": "edit_agent", "agent": "pay-web", "name": "pay-web",
                   "fields": {"cli": "claude"}}),
            OrgEdit::EditAgent {
                key: agent("pay-web"),
                draft: AgentDraft {
                    name: agent("pay-web"),
                    fields: claude,
                    goal: false,
                },
            },
        ),
        (
            json!({"op": "move", "node": {"agent": "pay-qa"},
                   "to": {"role": "QA", "team": "Payments"}}),
            OrgEdit::Move {
                node: NodeKey::Agent(agent("pay-qa")),
                to: MoveTarget::Into(NodeKey::Role(role_key(Some("Payments"), "QA"))),
            },
        ),
        (
            json!({"op": "move", "node": {"role": "QA", "team": "Payments"},
                   "to": {"duo": true}}),
            OrgEdit::Move {
                node: NodeKey::Role(role_key(Some("Payments"), "QA")),
                to: MoveTarget::Into(NodeKey::Duo),
            },
        ),
        (
            json!({"op": "move", "node": {"team": "Growth"},
                   "to": {"before_team": "Payments"}}),
            OrgEdit::Move {
                node: NodeKey::Team(node("Growth")),
                to: MoveTarget::Before(node("Payments")),
            },
        ),
        (
            json!({"op": "move", "node": {"team": "Growth"}, "to": "end"}),
            OrgEdit::Move {
                node: NodeKey::Team(node("Growth")),
                to: MoveTarget::End,
            },
        ),
        (
            json!({"op": "remove", "node": {"role": "QA", "team": "Payments"}}),
            OrgEdit::Delete(NodeKey::Role(role_key(Some("Payments"), "QA"))),
        ),
    ]
}
