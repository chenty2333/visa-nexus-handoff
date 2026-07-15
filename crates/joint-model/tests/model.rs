use joint_model::{ApplyResult, Event, JointState, Phase};
use proptest::prelude::*;

const EVENTS: &[Event] = &[
    Event::RegisterEffect,
    Event::CommitEffectCurrentBinding,
    Event::MarkTombstone,
    Event::SourcePublish,
    Event::PrepareIntentA,
    Event::PrepareIntentB,
    Event::PrepareIntentWrongEpoch,
    Event::BeginFreeze,
    Event::BeginFreezeWrongEpoch,
    Event::BeginFreezeWrongHandoff,
    Event::QuiesceCommitted,
    Event::IssueFreezeReceipt,
    Event::PrepareDestinationA,
    Event::PrepareDestinationB,
    Event::PrepareDestinationStaleGeneration,
    Event::PrepareDestinationStaleSnapshot,
    Event::SealPrepared,
    Event::ProbeWrongScopeReceipt,
    Event::ProbeWrongLeaseReceipt,
    Event::ProbeStaleFreezeReceipt,
    Event::ProbeWrongRegistryReceipt,
    Event::ProbeWrongHandoffReceipt,
    Event::DecideAbort,
    Event::DecideCommit,
    Event::ObserveUnknown,
    Event::QueryDecision,
    Event::ThawCurrentAbort,
    Event::ThawCurrentCommit,
    Event::ThawStaleGeneration,
    Event::ThawWrongHandoff,
    Event::CloseCurrentCommit,
    Event::CloseCurrentAbort,
    Event::CloseStaleGeneration,
    Event::RetainClosure,
    Event::RetryRetainedClose,
    Event::ActivateDestinationA,
    Event::ActivateDestinationB,
    Event::ActivateStaleClosure,
    Event::CrashSource,
    Event::RecoverSource,
    Event::CrashDestination,
    Event::RecoverDestination,
    Event::CrashService,
    Event::RebindService,
    Event::CrashCoordinator,
    Event::RecoverCoordinator,
    Event::CommitEffectOldBinding,
];

#[test]
fn nominal_commit_activates_only_after_source_close() {
    let mut state = JointState::default();
    for event in [
        Event::PrepareIntentA,
        Event::BeginFreeze,
        Event::QuiesceCommitted,
        Event::IssueFreezeReceipt,
        Event::PrepareDestinationA,
        Event::SealPrepared,
        Event::DecideCommit,
        Event::QueryDecision,
        Event::CloseCurrentCommit,
        Event::ActivateDestinationA,
    ] {
        state.apply(event).unwrap();
        state.check_invariants().unwrap();
    }
    assert_eq!(state.phase, Phase::DestinationActive);
}

#[test]
fn rejected_transitions_are_failure_atomic() {
    let mut state = JointState::default();
    state.apply(Event::PrepareIntentA).unwrap();
    state.apply(Event::BeginFreeze).unwrap();
    let before = state.clone();
    assert!(matches!(
        state.apply(Event::CommitEffectCurrentBinding).unwrap(),
        ApplyResult::Rejected(_)
    ));
    assert_eq!(state, before);
}

#[test]
fn retained_closure_keeps_destination_inactive_until_retry_closes_source() {
    let mut state = JointState::default();
    for event in [
        Event::PrepareIntentA,
        Event::BeginFreeze,
        Event::QuiesceCommitted,
        Event::IssueFreezeReceipt,
        Event::PrepareDestinationA,
        Event::SealPrepared,
        Event::DecideCommit,
        Event::QueryDecision,
        Event::RetainClosure,
    ] {
        state.apply(event).unwrap();
    }
    assert_eq!(state.phase, Phase::ClosureRetained);
    assert!(matches!(state.apply(Event::ActivateDestinationA).unwrap(), ApplyResult::Rejected(_)));
    state.apply(Event::RetryRetainedClose).unwrap();
    state.apply(Event::ActivateDestinationA).unwrap();
    assert_eq!(state.phase, Phase::DestinationActive);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn arbitrary_bounded_event_sequences_preserve_invariants(
        indices in prop::collection::vec(0usize..EVENTS.len(), 0..96),
    ) {
        let mut state = JointState::default();
        for index in indices {
            let before = state.clone();
            let result = state.apply(EVENTS[index]).unwrap();
            state.check_invariants().unwrap();
            if matches!(result, ApplyResult::Rejected(_) | ApplyResult::Idempotent) {
                prop_assert_eq!(&state, &before);
            }
        }
    }
}
