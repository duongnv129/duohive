//! Tests for the review card (TD §5.8, LU.7).

use std::time::Duration;

use super::*;
use crate::duo::REVIEW_TASK;
use crate::settings::Settings;
use crate::usage::{Feature, MAX_REVIEW_PROPOSALS, REVIEW_AFTER_TASKS, REVIEW_OPEN_LIMIT};

/// `pay-qa` finishes `n` more tasks (the first call also starts it).
fn finish_tasks(h: &mut Harness, n: u32) {
    if h.state("pay-qa") == AgentState::Stopped {
        working(h, "pay-qa");
        hook(h, "pay-qa", "turn-end");
    }
    for _ in 0..n {
        hook(h, "pay-qa", "busy");
        hook(h, "pay-qa", "turn-end");
    }
}

fn review_cards(h: &Harness) -> Vec<Card> {
    h.engine
        .cards
        .iter()
        .filter(|c| c.source == CardSource::Review)
        .cloned()
        .collect()
}

fn n_tasks() -> u32 {
    REVIEW_AFTER_TASKS
}

/// The review card is raised after 20 finished tasks, with Duo idle.
fn with_review_card() -> (Harness, CardId) {
    let mut h = Harness::new();
    idle(&mut h, "Duo");
    // `finish_tasks` counts the first task started by `working`.
    finish_tasks(&mut h, n_tasks() - 1);
    let [card] = review_cards(&h).try_into().expect("one review card");
    (h, card.id)
}

#[test]
fn the_twentieth_finished_task_raises_one_review_card() {
    let mut h = Harness::new();
    finish_tasks(&mut h, n_tasks() - 2);
    assert!(review_cards(&h).is_empty(), "raised too early");
    hook(&mut h, "pay-qa", "busy");
    let out = hook(&mut h, "pay-qa", "turn-end");
    let raised = raised(&out);
    assert_eq!(raised.len(), 1);
    assert!(matches!(
        raised[0].change,
        CardChange::Review { tasks, .. } if tasks == n_tasks()
    ));
    // No second card while one is pending.
    finish_tasks(&mut h, n_tasks());
    assert_eq!(review_cards(&h).len(), 1);
}

#[test]
fn no_review_card_with_the_offer_or_recording_off_and_duos_tasks_do_not_count() {
    for settings in [
        Settings {
            offer_reviews: false,
            ..Settings::default()
        },
        Settings {
            record_usage: false,
            ..Settings::default()
        },
    ] {
        let mut h = Setup {
            settings,
            ..Setup::default()
        }
        .build();
        finish_tasks(&mut h, n_tasks() + 1);
        assert!(review_cards(&h).is_empty());
    }
    let mut h = Harness::new();
    idle(&mut h, "Duo");
    for _ in 0..(n_tasks() + 1) {
        hook(&mut h, "Duo", "busy");
        hook(&mut h, "Duo", "turn-end");
    }
    assert!(review_cards(&h).is_empty(), "Duo's own tasks count");
}

#[test]
fn raising_the_card_does_not_change_duos_state() {
    let mut h = Harness::new();
    finish_tasks(&mut h, n_tasks() - 1);
    assert_eq!(review_cards(&h).len(), 1);
    assert_eq!(h.state("Duo"), AgentState::Stopped);
    assert_eq!(starts_of(&h, "Duo"), 0);
}

#[test]
fn approving_starts_a_stopped_duo_and_types_the_review_task_unframed() {
    let mut h = Harness::new();
    finish_tasks(&mut h, n_tasks() - 1);
    let card = review_cards(&h)[0].id;
    let events = approve(&mut h, card.0);
    assert_eq!(answered(&events), [(card, CardOutcome::Approved)]);
    assert_eq!(starts_of(&h, "Duo"), 1);
    let m = h
        .engine
        .inbox
        .iter()
        .find(|m| m.to == n("Duo"))
        .expect("a message to Duo");
    assert_eq!(
        (&m.from, m.kind, m.text.as_str()),
        (&Sender::You, MessageKind::Text, REVIEW_TASK)
    );
}

#[test]
fn the_review_opens_when_its_task_is_delivered_not_at_approval() {
    let mut h = Harness::new();
    idle(&mut h, "Duo");
    hook(&mut h, "Duo", "busy");
    finish_tasks(&mut h, n_tasks() - 1);
    let card = review_cards(&h)[0].id;
    approve(&mut h, card.0);
    assert!(h.engine.open_review.is_none(), "opened at approval");
    // Duo's turn ends, the task is typed in and taken.
    hook(&mut h, "Duo", "turn-end");
    hook(&mut h, "Duo", "busy");
    assert_eq!(h.engine.open_review.as_ref().map(|r| r.card), Some(card));
}

#[test]
fn rejecting_counts_the_next_twenty_from_now() {
    let (mut h, card) = with_review_card();
    reject(&mut h, card.0);
    finish_tasks(&mut h, n_tasks() - 1);
    assert!(review_cards(&h).is_empty(), "asked again after 19");
    finish_tasks(&mut h, 1);
    assert_eq!(review_cards(&h).len(), 1);
    // A rejection tells Duo nothing.
    assert!(h.engine.inbox.iter().all(|m| m.to != n("Duo")));
}

/// Duo's review is open: the card approved, its task delivered.
fn open_review() -> (Harness, CardId) {
    let (mut h, card) = with_review_card();
    approve(&mut h, card.0);
    hook(&mut h, "Duo", "busy");
    assert!(h.engine.open_review.is_some());
    (h, card)
}

#[test]
fn a_fourth_proposal_in_one_review_is_refused_review_limit() {
    let (mut h, _) = open_review();
    for _ in 0..MAX_REVIEW_PROPOSALS {
        pend(&mut h, add_web());
        h.engine.cards.clear();
    }
    let (result, _) = propose(&mut h, add_web());
    assert_eq!(result.unwrap_err().code, ErrorCode::ReviewLimit);
    // Its turn ends: proposals are ordinary again.
    hook(&mut h, "Duo", "turn-end");
    assert!(h.engine.open_review.is_none());
    pend(&mut h, add_web());
}

#[test]
fn the_review_limit_ends_after_review_open_limit() {
    let (mut h, _) = open_review();
    h.clock.advance(REVIEW_OPEN_LIMIT + Duration::from_secs(1));
    h.input(Input::Tick);
    assert!(h.engine.open_review.is_none());
}

#[test]
fn a_proposal_during_a_review_carries_its_id_and_reason() {
    let (mut h, review) = open_review();
    let (result, _) = call(
        &mut h,
        "Duo",
        ToolCall::ProposeOrgChange {
            change: Box::new(add_web()),
            reason: Some("QA was stopped 6 of 9 times".into()),
        },
    );
    let Ok(ToolOk::Pending { card }) = result else {
        panic!("{result:?}");
    };
    let stored = stored_card(&h, card.0);
    assert_eq!(stored.review, Some(review.0));
    assert_eq!(
        stored.reason.as_deref(),
        Some("QA was stopped 6 of 9 times")
    );
}

#[test]
fn the_review_card_survives_a_restart_and_keeps_its_figures() {
    let (h, card) = with_review_card();
    let figures = review_cards(&h)[0].change.clone();
    let mut again = Setup {
        store: h.store.clone(),
        start: T0 + Duration::from_secs(60),
        ..Setup::default()
    }
    .build();
    let events = again.engine.start_up();
    let Some(Event::Snapshot(snap)) = events.first() else {
        panic!("no snapshot");
    };
    assert_eq!(snap.cards.len(), 1);
    assert_eq!(snap.cards[0].id, card);
    assert_eq!(snap.cards[0].change, figures);
    // The count carries over: one more finished task is not a second card.
    finish_tasks(&mut again, 1);
    assert_eq!(review_cards(&again).len(), 1);
}

#[test]
fn cards_are_counted_when_raised_and_when_answered() {
    let (mut h, id) = with_review_card();
    let counted = |h: &Harness, f: Feature| h.engine.counts.get(&f).copied().unwrap_or(0);
    assert_eq!(counted(&h, Feature::CardFromReview), 1);
    h.send(Command::ApproveCard {
        card: id,
        edited: None,
    });
    assert_eq!(counted(&h, Feature::CardApproved), 1);
    assert_eq!(counted(&h, Feature::CardRejected), 0);
    let (mut h, id) = with_review_card();
    h.send(Command::RejectCard { card: id });
    assert_eq!(counted(&h, Feature::CardRejected), 1);
    assert_eq!(counted(&h, Feature::CardApproved), 0);
}

#[test]
fn review_now_raises_the_card_only_when_a_finished_task_exists() {
    let mut h = Harness::new();
    let out = h.send(Command::ReviewNow);
    assert!(
        matches!(out.as_slice(), [Event::CommandRejected { reason }] if reason.contains("no finished task")),
        "{out:?}"
    );
    assert!(review_cards(&h).is_empty());
    finish_tasks(&mut h, 2);
    h.send(Command::ReviewNow);
    let cards = review_cards(&h);
    assert_eq!(cards.len(), 1);
    assert!(matches!(
        cards[0].change,
        CardChange::Review { tasks, .. } if tasks == 3
    ));
    // One at a time.
    let out = h.send(Command::ReviewNow);
    assert!(matches!(out.as_slice(), [Event::CommandRejected { .. }]));
    assert_eq!(review_cards(&h).len(), 1);
}

#[test]
fn review_now_works_with_automatic_offers_turned_off() {
    let mut h = Harness::new();
    h.send(Command::UpdateSettings(Settings {
        offer_reviews: false,
        ..Settings::default()
    }));
    finish_tasks(&mut h, 1);
    h.send(Command::ReviewNow);
    assert_eq!(review_cards(&h).len(), 1);
}

#[test]
fn a_review_started_by_launching_a_stopped_duo_opens_when_the_launch_takes_it() {
    let mut h = Harness::new();
    finish_tasks(&mut h, n_tasks() - 1);
    let card = review_cards(&h)[0].id;
    approve(&mut h, card.0);
    assert_eq!(starts_of(&h, "Duo"), 1);
    assert_eq!(h.engine.open_review.as_ref().map(|r| r.card), Some(card));
}

#[test]
fn no_second_review_is_offered_while_one_is_queued_or_running() {
    let mut h = Harness::new();
    idle(&mut h, "Duo");
    hook(&mut h, "Duo", "busy");
    finish_tasks(&mut h, n_tasks() - 1);
    let card = review_cards(&h)[0].id;
    approve(&mut h, card.0);
    // The first review's task is queued behind Duo's turn.
    finish_tasks(&mut h, n_tasks());
    assert!(
        review_cards(&h).is_empty(),
        "offered while a review is queued"
    );
    let refused = |h: &mut Harness, when: &str| {
        let events = h.engine.review_now();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::CommandRejected { .. })),
            "review now was not refused while a review is {when}: {events:?}"
        );
        assert!(review_cards(h).is_empty(), "a card was raised while {when}");
    };
    refused(&mut h, "queued");
    // Duo takes the task: the review is running, and still blocks a second.
    hook(&mut h, "Duo", "turn-end");
    hook(&mut h, "Duo", "busy");
    assert!(h.engine.open_review.is_some());
    finish_tasks(&mut h, 1);
    refused(&mut h, "running");
}

#[test]
fn a_review_task_that_could_not_start_duo_does_not_block_later_reviews() {
    use crate::cli_kind::CliKind;
    use crate::testkit::StubAdapter;
    let mut h = Setup {
        claude: StubAdapter::new(CliKind::Claude).with_launch_error("bad model"),
        ..Setup::default()
    }
    .build();
    h.engine.finished_since = n_tasks();
    let events = h.engine.review_now();
    assert!(!events.is_empty());
    let card = review_cards(&h)[0].id;
    approve(&mut h, card.0);
    assert!(h.engine.review_task.is_none(), "a dropped task is kept");
    h.engine.finished_since = n_tasks();
    let events = h.engine.review_now();
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, Event::CommandRejected { .. })),
        "{events:?}"
    );
    assert_eq!(review_cards(&h).len(), 1);
}

#[test]
fn a_review_closes_when_duo_fails_or_stops_while_starting() {
    let mut h = Harness::new();
    finish_tasks(&mut h, n_tasks() - 1);
    let card = review_cards(&h)[0].id;
    approve(&mut h, card.0);
    assert_eq!(h.state("Duo"), AgentState::Starting);
    assert!(h.engine.open_review.is_some());
    h.input(Input::Runtime(RuntimeEvent::StartFailed {
        agent: n("Duo"),
        reason: "branch exists".into(),
    }));
    assert!(
        h.engine.open_review.is_none(),
        "left open after a failed start"
    );
    h.engine.finished_since = n_tasks();
    let events = h.engine.review_now();
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, Event::CommandRejected { .. })),
        "{events:?}"
    );
}

/// The runtime found a question on Duo's screen before any text went in (TD §5.5).
fn question_held(h: &mut Harness) -> Vec<Event> {
    h.input(Input::Runtime(RuntimeEvent::PasteFailed {
        agent: n("Duo"),
        reason: "Duo has a question open".into(),
        held_by: Some(crate::ports::HeldBy::Question { unsent: true }),
    }))
}

/// You answer the question in Duo's terminal and leave it.
fn answer_in_terminal(h: &mut Harness) {
    h.send(Command::Typing {
        agent: Some(n("Duo")),
    });
    h.send(Command::Typing { agent: None });
}

fn pastes_of(h: &Harness, text: &str) -> usize {
    pastes_to(h, "Duo").iter().filter(|p| *p == text).count()
}

#[test]
fn a_review_request_held_back_by_a_question_waits_then_opens_the_review() {
    let (mut h, card) = with_review_card();
    approve(&mut h, card.0);
    let events = question_held(&mut h);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::MessageDropped { .. })),
        "{events:?}"
    );
    h.tick_at(Duration::from_secs(20));
    assert_eq!(
        pastes_of(&h, REVIEW_TASK),
        1,
        "typed into the open question"
    );
    assert!(h.engine.open_review.is_none());
    answer_in_terminal(&mut h);
    assert_eq!(pastes_of(&h, REVIEW_TASK), 2);
    hook(&mut h, "Duo", "busy");
    assert_eq!(h.engine.open_review.as_ref().map(|r| r.card), Some(card));
    for _ in 0..MAX_REVIEW_PROPOSALS {
        pend(&mut h, add_web());
        h.engine.cards.clear();
    }
    let (result, _) = propose(&mut h, add_web());
    assert_eq!(result.unwrap_err().code, ErrorCode::ReviewLimit);
    hook(&mut h, "Duo", "turn-end");
    assert_eq!(pastes_of(&h, REVIEW_TASK), 2, "delivered twice");
}

#[test]
fn your_text_held_back_ahead_of_a_review_request_comes_back_alone() {
    let (mut h, card) = with_review_card();
    h.send(Command::SendMessage {
        to: n("Duo"),
        text: "hello".into(),
    });
    approve(&mut h, card.0);
    let events = question_held(&mut h);
    let dropped: Vec<&str> = events
        .iter()
        .filter_map(|e| match e {
            Event::MessageDropped { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, ["hello"]);
    // The request is tried next, and held back by the same question.
    question_held(&mut h);
    answer_in_terminal(&mut h);
    hook(&mut h, "Duo", "busy");
    assert_eq!(h.engine.open_review.as_ref().map(|r| r.card), Some(card));
}

#[test]
fn a_cards_answer_held_back_by_a_question_waits_for_the_answer() {
    let mut h = Harness::new();
    idle(&mut h, "Duo");
    pend(&mut h, add_web());
    let card = h.engine.cards[0].id;
    approve(&mut h, card.0);
    let before = pastes_to(&h, "Duo").len();
    assert!(before > 0, "the answer was not typed");
    question_held(&mut h);
    answer_in_terminal(&mut h);
    assert_eq!(pastes_to(&h, "Duo").len(), before + 1);
    hook(&mut h, "Duo", "busy");
    let m = h
        .engine
        .inbox
        .iter()
        .find(|m| m.kind == MessageKind::CardAnswer(card));
    assert_eq!(m.map(|m| m.status.clone()), Some(MessageStatus::Delivered));
}
