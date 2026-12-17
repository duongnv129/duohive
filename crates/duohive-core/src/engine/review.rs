//! The review card (TD §5.8): raised after enough finished tasks, answered by starting Duo on a
//! review, and a review's limit of three proposals.

use super::Engine;
use crate::card::{CardChange, CardId, CardSource, ReviewRow};
use crate::duo::REVIEW_TASK;
use crate::event::Event;
use crate::inbox::{MessageId, MessageKind, MessageStatus, Sender};
use crate::status::AgentState;
use crate::time::Millis;
use crate::tool::{ErrorCode, ToolError};
use crate::usage::{MAX_REVIEW_PROPOSALS, REVIEW_AFTER_TASKS, REVIEW_OPEN_LIMIT, build_digest};

/// The most roles a review card shows figures for.
const HEADLINE_ROLES: usize = 3;

/// A review being run: its task was delivered and Duo's turn has not ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OpenReview {
    /// The review card.
    pub card: CardId,
    /// When its task was delivered.
    pub opened_at: Millis,
    /// Proposals made so far.
    pub proposals: u32,
    /// Where `read_stats` starts: the answer before this review's own, so the tasks that raised
    /// its card are in. Fixed when the review opens, whatever is answered later.
    pub since: Option<Millis>,
}

impl Engine {
    /// A finished task closed: offers a review once enough have finished since the last one.
    pub(super) fn offer_review(&mut self, out: &mut Vec<Event>) {
        self.finished_since += 1;
        if !self.settings.offer_reviews
            || self.review_in_flight()
            || self.finished_since < REVIEW_AFTER_TASKS
        {
            return;
        }
        let rows = self.headline_rows(out);
        let change = CardChange::Review {
            tasks: self.finished_since,
            rows,
        };
        self.raise_card(CardSource::Review, change, None, out);
    }

    /// A review card is waiting, or an approved review is queued for Duo or running.
    fn review_in_flight(&self) -> bool {
        self.review_task.is_some()
            || self.open_review.is_some()
            || self.cards.iter().any(|c| c.source == CardSource::Review)
    }

    /// `ReviewNow`: raises the review card at once, whatever the automatic offer says, when a
    /// task has finished since the last review and no review card is waiting.
    pub(super) fn review_now(&mut self) -> Vec<Event> {
        if !self.settings.record_usage {
            return super::reject("usage recording is off, so there is nothing to review");
        }
        if self.finished_since == 0 {
            return super::reject("no finished task to review yet");
        }
        if self.review_in_flight() {
            return super::reject("a review is already waiting");
        }
        let mut out = Vec::new();
        let rows = self.headline_rows(&mut out);
        let change = CardChange::Review {
            tasks: self.finished_since,
            rows,
        };
        self.raise_card(CardSource::Review, change, None, &mut out);
        out
    }

    /// The headline figures: the roles with the most counted tasks.
    fn headline_rows(&mut self, out: &mut Vec<Event>) -> Vec<ReviewRow> {
        let Some(usage) = self.usage_write(out, |store| store.load_usage(None)) else {
            return Vec::new();
        };
        let digest = build_digest(&usage.raw, &usage.summaries, &[], &[]);
        digest
            .roles
            .into_iter()
            .take(HEADLINE_ROLES)
            .map(|g| ReviewRow {
                role: g.role,
                tasks: g.counted,
                stopped_permille: g.stopped_permille,
                errored_permille: g.errored_permille,
            })
            .collect()
    }

    /// Erase: the figures a pending review card holds are emptied; the card stays.
    pub(super) fn empty_review_cards(&mut self, out: &mut Vec<Event>) {
        let emptied: Vec<usize> = self
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(c.change, CardChange::Review { .. }))
            .map(|(at, _)| at)
            .collect();
        for at in emptied {
            self.cards[at].change = CardChange::Review {
                tasks: 0,
                rows: Vec::new(),
            };
            let card = self.cards[at].clone();
            if let Err(e) = self.ports.store.save_card(&card) {
                out.push(Event::CommandRejected {
                    reason: format!("couldn't save state: {e}"),
                });
            }
        }
    }

    /// A review card was answered: the count starts again, and an approval gives Duo the task.
    pub(super) fn review_answered(&mut self, card: CardId, approved: bool, out: &mut Vec<Event>) {
        self.review_answers.push(self.ports.clock.now());
        self.finished_since = 0;
        if !approved {
            return;
        }
        let duo = self.org.duo.name.clone();
        // Your text, so it starts a stopped Duo (the one card that does).
        match self.send(
            Sender::You,
            &duo,
            MessageKind::Text,
            REVIEW_TASK.to_owned(),
            out,
        ) {
            Ok((message, _)) => {
                self.review_task = Some((message, card));
                // A launch takes its message inside `send`, before the task was recorded.
                let taken = self
                    .inbox
                    .iter()
                    .any(|m| m.id == message && m.status == MessageStatus::Delivered);
                if taken {
                    self.review_delivered(message);
                }
            }
            Err(e) => {
                tracing::warn!(card = card.0, error = %e.message, "review task not sent to Duo");
            }
        }
    }

    /// Message `id` was taken: when it is a review's task, the review opens.
    pub(super) fn review_delivered(&mut self, id: MessageId) {
        let Some((message, card)) = self.review_task else {
            return;
        };
        if message == id {
            self.review_task = None;
            self.open_review = Some(OpenReview {
                card,
                opened_at: self.ports.clock.now(),
                proposals: 0,
                since: self
                    .review_answers
                    .len()
                    .checked_sub(2)
                    .map(|i| self.review_answers[i]),
            });
        }
    }

    /// The review's task will never be delivered.
    pub(super) fn review_dropped(&mut self, id: MessageId) {
        if self.review_task.is_some_and(|(message, _)| message == id) {
            self.review_task = None;
        }
    }

    /// Duo's turn ended or it stopped: the review closes.
    pub(super) fn review_status_changed(
        &mut self,
        agent: &crate::names::AgentName,
        before: AgentState,
        to: AgentState,
    ) {
        let busy = |s: AgentState| {
            matches!(
                s,
                AgentState::Starting | AgentState::Working | AgentState::Waiting
            )
        };
        if self.org.is_duo(agent) && busy(before) && !busy(to) {
            self.open_review = None;
        }
    }

    /// When the open review ends by time.
    pub(super) fn review_deadline(&self) -> Option<Millis> {
        self.open_review
            .as_ref()
            .map(|r| r.opened_at + REVIEW_OPEN_LIMIT)
    }

    /// The tick: a review open past `REVIEW_OPEN_LIMIT` closes.
    pub(super) fn expire_review(&mut self, now: Millis) {
        if self.review_deadline().is_some_and(|due| due <= now) {
            self.open_review = None;
        }
    }

    /// A proposal counts against the open review's limit of three.
    pub(super) fn count_proposal(&mut self) -> Result<(), ToolError> {
        let Some(review) = self.open_review.as_mut() else {
            return Ok(());
        };
        if review.proposals >= MAX_REVIEW_PROPOSALS {
            return Err(ToolError::new(
                ErrorCode::ReviewLimit,
                format!("a review proposes at most {MAX_REVIEW_PROPOSALS} changes"),
            ));
        }
        review.proposals += 1;
        Ok(())
    }

    /// The review a Duo card raised now belongs to.
    pub(super) fn review_tag(&self) -> Option<u64> {
        self.open_review.as_ref().map(|r| r.card.0)
    }

    /// Start-up: when each review was answered and the finished tasks since the last.
    pub(super) fn review_start_up(&mut self, out: &mut Vec<Event>) {
        if let Some(answers) = self.usage_write(out, |store| store.review_answers()) {
            self.review_answers = answers;
        }
        let since = self.review_answers.last().copied().unwrap_or(Millis(0));
        if let Some(n) = self.usage_write(out, |store| store.count_finished_since(since)) {
            self.finished_since = n;
        }
    }
}
