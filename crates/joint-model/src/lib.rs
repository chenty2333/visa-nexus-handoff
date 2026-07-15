use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

pub const HANDOFF_ID: &str = "handoff-00000000000000000000000000000001";
pub const REGISTRY_INSTANCE: u64 = 1;
pub const SCOPE_ID: u64 = 42;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Destination {
    A,
    B,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Owner {
    Source,
    DestinationA,
    DestinationB,
}

impl From<Destination> for Owner {
    fn from(value: Destination) -> Self {
        match value {
            Destination::A => Self::DestinationA,
            Destination::B => Self::DestinationB,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    OwnedSource,
    PrepareIntent,
    Freezing,
    FreezeReady,
    FrozenBlocked,
    DestinationPrepared,
    PreparedFrozen,
    AbortDecided,
    CommitDecided,
    ClosureRetained,
    SourceThawed,
    SourceClosed,
    DestinationActive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decision {
    Unknown,
    Abort,
    Commit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceAuthority {
    Active,
    Frozen,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DestinationAuthority {
    Absent,
    Prepared,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Event {
    RegisterEffect,
    CommitEffectCurrentBinding,
    CommitEffectOldBinding,
    MarkTombstone,
    SourcePublish,
    PrepareIntentA,
    PrepareIntentB,
    PrepareIntentWrongEpoch,
    BeginFreeze,
    BeginFreezeWrongEpoch,
    BeginFreezeWrongHandoff,
    QuiesceCommitted,
    IssueFreezeReceipt,
    PrepareDestinationA,
    PrepareDestinationB,
    PrepareDestinationStaleGeneration,
    PrepareDestinationStaleSnapshot,
    SealPrepared,
    ProbeWrongScopeReceipt,
    ProbeWrongLeaseReceipt,
    ProbeStaleFreezeReceipt,
    ProbeWrongRegistryReceipt,
    ProbeWrongHandoffReceipt,
    DecideAbort,
    DecideCommit,
    ObserveUnknown,
    QueryDecision,
    ThawCurrentAbort,
    ThawCurrentCommit,
    ThawStaleGeneration,
    ThawWrongHandoff,
    CloseCurrentCommit,
    CloseCurrentAbort,
    CloseStaleGeneration,
    RetainClosure,
    RetryRetainedClose,
    ActivateDestinationA,
    ActivateDestinationB,
    ActivateStaleClosure,
    CrashSource,
    RecoverSource,
    CrashDestination,
    RecoverDestination,
    CrashService,
    RebindService,
    CrashCoordinator,
    RecoverCoordinator,
}

impl Event {
    pub const fn id(self) -> &'static str {
        match self {
            Self::RegisterEffect => "register-effect",
            Self::CommitEffectCurrentBinding => "commit-effect-current-binding",
            Self::CommitEffectOldBinding => "commit-effect-old-binding",
            Self::MarkTombstone => "mark-tombstone",
            Self::SourcePublish => "source-publish",
            Self::PrepareIntentA => "prepare-intent-a",
            Self::PrepareIntentB => "prepare-intent-b",
            Self::PrepareIntentWrongEpoch => "prepare-intent-wrong-epoch",
            Self::BeginFreeze => "begin-freeze",
            Self::BeginFreezeWrongEpoch => "begin-freeze-wrong-epoch",
            Self::BeginFreezeWrongHandoff => "begin-freeze-wrong-handoff",
            Self::QuiesceCommitted => "quiesce-committed",
            Self::IssueFreezeReceipt => "issue-freeze-receipt",
            Self::PrepareDestinationA => "prepare-destination-a",
            Self::PrepareDestinationB => "prepare-destination-b",
            Self::PrepareDestinationStaleGeneration => "prepare-destination-stale-generation",
            Self::PrepareDestinationStaleSnapshot => "prepare-destination-stale-snapshot",
            Self::SealPrepared => "seal-prepared",
            Self::ProbeWrongScopeReceipt => "probe-wrong-scope-receipt",
            Self::ProbeWrongLeaseReceipt => "probe-wrong-lease-receipt",
            Self::ProbeStaleFreezeReceipt => "probe-stale-freeze-receipt",
            Self::ProbeWrongRegistryReceipt => "probe-wrong-registry-receipt",
            Self::ProbeWrongHandoffReceipt => "probe-wrong-handoff-receipt",
            Self::DecideAbort => "decide-abort",
            Self::DecideCommit => "decide-commit",
            Self::ObserveUnknown => "observe-unknown",
            Self::QueryDecision => "query-decision",
            Self::ThawCurrentAbort => "thaw-current-abort",
            Self::ThawCurrentCommit => "thaw-current-commit",
            Self::ThawStaleGeneration => "thaw-stale-generation",
            Self::ThawWrongHandoff => "thaw-wrong-handoff",
            Self::CloseCurrentCommit => "close-current-commit",
            Self::CloseCurrentAbort => "close-current-abort",
            Self::CloseStaleGeneration => "close-stale-generation",
            Self::RetainClosure => "retain-closure",
            Self::RetryRetainedClose => "retry-retained-close",
            Self::ActivateDestinationA => "activate-destination-a",
            Self::ActivateDestinationB => "activate-destination-b",
            Self::ActivateStaleClosure => "activate-stale-closure",
            Self::CrashSource => "crash-source",
            Self::RecoverSource => "recover-source",
            Self::CrashDestination => "crash-destination",
            Self::RecoverDestination => "recover-destination",
            Self::CrashService => "crash-service",
            Self::RebindService => "rebind-service",
            Self::CrashCoordinator => "crash-coordinator",
            Self::RecoverCoordinator => "recover-coordinator",
        }
    }

    pub fn parse(value: &str) -> Result<Self, ModelError> {
        let event = match value {
            "register-effect" => Self::RegisterEffect,
            "commit-effect-current-binding" => Self::CommitEffectCurrentBinding,
            "commit-effect-old-binding" => Self::CommitEffectOldBinding,
            "mark-tombstone" => Self::MarkTombstone,
            "source-publish" => Self::SourcePublish,
            "prepare-intent-a" => Self::PrepareIntentA,
            "prepare-intent-b" => Self::PrepareIntentB,
            "prepare-intent-wrong-epoch" => Self::PrepareIntentWrongEpoch,
            "begin-freeze" => Self::BeginFreeze,
            "begin-freeze-wrong-epoch" => Self::BeginFreezeWrongEpoch,
            "begin-freeze-wrong-handoff" => Self::BeginFreezeWrongHandoff,
            "quiesce-committed" => Self::QuiesceCommitted,
            "issue-freeze-receipt" => Self::IssueFreezeReceipt,
            "prepare-destination-a" => Self::PrepareDestinationA,
            "prepare-destination-b" => Self::PrepareDestinationB,
            "prepare-destination-stale-generation" => Self::PrepareDestinationStaleGeneration,
            "prepare-destination-stale-snapshot" => Self::PrepareDestinationStaleSnapshot,
            "seal-prepared" => Self::SealPrepared,
            "probe-wrong-scope-receipt" => Self::ProbeWrongScopeReceipt,
            "probe-wrong-lease-receipt" => Self::ProbeWrongLeaseReceipt,
            "probe-stale-freeze-receipt" => Self::ProbeStaleFreezeReceipt,
            "probe-wrong-registry-receipt" => Self::ProbeWrongRegistryReceipt,
            "probe-wrong-handoff-receipt" => Self::ProbeWrongHandoffReceipt,
            "decide-abort" => Self::DecideAbort,
            "decide-commit" => Self::DecideCommit,
            "observe-unknown" => Self::ObserveUnknown,
            "query-decision" => Self::QueryDecision,
            "thaw-current-abort" => Self::ThawCurrentAbort,
            "thaw-current-commit" => Self::ThawCurrentCommit,
            "thaw-stale-generation" => Self::ThawStaleGeneration,
            "thaw-wrong-handoff" => Self::ThawWrongHandoff,
            "close-current-commit" => Self::CloseCurrentCommit,
            "close-current-abort" => Self::CloseCurrentAbort,
            "close-stale-generation" => Self::CloseStaleGeneration,
            "retain-closure" => Self::RetainClosure,
            "retry-retained-close" => Self::RetryRetainedClose,
            "activate-destination-a" => Self::ActivateDestinationA,
            "activate-destination-b" => Self::ActivateDestinationB,
            "activate-stale-closure" => Self::ActivateStaleClosure,
            "crash-source" => Self::CrashSource,
            "recover-source" => Self::RecoverSource,
            "crash-destination" => Self::CrashDestination,
            "recover-destination" => Self::RecoverDestination,
            "crash-service" => Self::CrashService,
            "rebind-service" => Self::RebindService,
            "crash-coordinator" => Self::CrashCoordinator,
            "recover-coordinator" => Self::RecoverCoordinator,
            _ => return Err(ModelError::new("unknown-event")),
        };
        Ok(event)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", content = "code", rename_all = "kebab-case")]
pub enum ApplyResult {
    Applied,
    Idempotent,
    Rejected(String),
}

impl ApplyResult {
    pub fn label(&self) -> String {
        match self {
            Self::Applied => "applied".to_owned(),
            Self::Idempotent => "idempotent".to_owned(),
            Self::Rejected(code) => format!("rejected:{code}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointState {
    pub phase: Phase,
    pub owner: Owner,
    pub owner_epoch: u64,
    pub selected_destination: Option<Destination>,
    pub decision: Decision,
    pub observed_decision: Decision,
    pub source_authority: SourceAuthority,
    pub destination_authority: DestinationAuthority,
    pub freeze_gate_closed: bool,
    pub freeze_generation: u64,
    pub source_state_version: u64,
    pub snapshot_state_version: Option<u64>,
    pub registered_effects: u64,
    pub committed_effects: u64,
    pub quiesced_committed_effects: u64,
    pub unresolved_tombstones: u64,
    pub frozen_registered_effects: u64,
    pub frozen_committed_effects: u64,
    pub destination_prepared: bool,
    pub closure_revision: u64,
    pub source_online: bool,
    pub destination_online: bool,
    pub service_online: bool,
    pub coordinator_online: bool,
    pub binding_epoch: u64,
    pub binding_epoch_at_freeze: Option<u64>,
    pub state_sequence: u64,
}

impl Default for JointState {
    fn default() -> Self {
        Self {
            phase: Phase::OwnedSource,
            owner: Owner::Source,
            owner_epoch: 1,
            selected_destination: None,
            decision: Decision::Unknown,
            observed_decision: Decision::Unknown,
            source_authority: SourceAuthority::Active,
            destination_authority: DestinationAuthority::Absent,
            freeze_gate_closed: false,
            freeze_generation: 0,
            source_state_version: 1,
            snapshot_state_version: None,
            registered_effects: 0,
            committed_effects: 0,
            quiesced_committed_effects: 0,
            unresolved_tombstones: 0,
            frozen_registered_effects: 0,
            frozen_committed_effects: 0,
            destination_prepared: false,
            closure_revision: 0,
            source_online: true,
            destination_online: true,
            service_online: true,
            coordinator_online: true,
            binding_epoch: 1,
            binding_epoch_at_freeze: None,
            state_sequence: 1,
        }
    }
}

impl JointState {
    pub fn apply(&mut self, event: Event) -> Result<ApplyResult, ModelError> {
        let before = self.clone();
        match self.apply_inner(event) {
            Ok(ApplyResult::Applied) => {
                self.state_sequence = self
                    .state_sequence
                    .checked_add(1)
                    .ok_or_else(|| ModelError::new("state-sequence-overflow"))?;
                if let Err(error) = self.check_invariants() {
                    *self = before;
                    return Err(error);
                }
                Ok(ApplyResult::Applied)
            }
            Ok(result @ ApplyResult::Idempotent) => {
                if *self != before {
                    *self = before;
                    return Err(ModelError::new("idempotent-transition-mutated-state"));
                }
                Ok(result)
            }
            Ok(ApplyResult::Rejected(code)) => {
                *self = before;
                Ok(ApplyResult::Rejected(code))
            }
            Err(error) => {
                *self = before;
                Err(error)
            }
        }
    }

    fn apply_inner(&mut self, event: Event) -> Result<ApplyResult, ModelError> {
        match event {
            Event::RegisterEffect => self.register_effect(),
            Event::CommitEffectCurrentBinding => self.commit_effect(self.binding_epoch),
            Event::CommitEffectOldBinding => {
                self.commit_effect(self.binding_epoch.saturating_sub(1))
            }
            Event::MarkTombstone => self.mark_tombstone(),
            Event::SourcePublish => self.source_publish(),
            Event::PrepareIntentA => self.prepare_intent(Destination::A, self.owner_epoch),
            Event::PrepareIntentB => self.prepare_intent(Destination::B, self.owner_epoch),
            Event::PrepareIntentWrongEpoch => {
                self.prepare_intent(Destination::A, self.owner_epoch.saturating_add(1))
            }
            Event::BeginFreeze => self.begin_freeze(HANDOFF_ID, self.owner_epoch),
            Event::BeginFreezeWrongEpoch => {
                self.begin_freeze(HANDOFF_ID, self.owner_epoch.saturating_add(1))
            }
            Event::BeginFreezeWrongHandoff => {
                self.begin_freeze("foreign-handoff", self.owner_epoch)
            }
            Event::QuiesceCommitted => self.quiesce_committed(),
            Event::IssueFreezeReceipt => self.issue_freeze_receipt(),
            Event::PrepareDestinationA => self.prepare_destination(
                Destination::A,
                self.freeze_generation,
                self.snapshot_state_version.unwrap_or_default(),
            ),
            Event::PrepareDestinationB => self.prepare_destination(
                Destination::B,
                self.freeze_generation,
                self.snapshot_state_version.unwrap_or_default(),
            ),
            Event::PrepareDestinationStaleGeneration => self.prepare_destination(
                self.selected_destination.unwrap_or(Destination::A),
                self.freeze_generation.saturating_sub(1),
                self.snapshot_state_version.unwrap_or_default(),
            ),
            Event::PrepareDestinationStaleSnapshot => self.prepare_destination(
                self.selected_destination.unwrap_or(Destination::A),
                self.freeze_generation,
                self.snapshot_state_version.unwrap_or_default().saturating_add(1),
            ),
            Event::SealPrepared => self.seal_prepared(),
            Event::ProbeWrongScopeReceipt => rejected("scope-mismatch"),
            Event::ProbeWrongLeaseReceipt => rejected("lease-epoch-mismatch"),
            Event::ProbeStaleFreezeReceipt => rejected("freeze-generation-mismatch"),
            Event::ProbeWrongRegistryReceipt => rejected("registry-instance-mismatch"),
            Event::ProbeWrongHandoffReceipt => rejected("handoff-id-mismatch"),
            Event::DecideAbort => self.decide(Decision::Abort),
            Event::DecideCommit => self.decide(Decision::Commit),
            Event::ObserveUnknown => self.observe_unknown(),
            Event::QueryDecision => self.query_decision(),
            Event::ThawCurrentAbort => self.thaw(Decision::Abort, Proof::Current),
            Event::ThawCurrentCommit => self.thaw(Decision::Commit, Proof::Current),
            Event::ThawStaleGeneration => self.thaw(Decision::Abort, Proof::StaleGeneration),
            Event::ThawWrongHandoff => self.thaw(Decision::Abort, Proof::WrongHandoff),
            Event::CloseCurrentCommit => self.close(Decision::Commit, Proof::Current),
            Event::CloseCurrentAbort => self.close(Decision::Abort, Proof::Current),
            Event::CloseStaleGeneration => self.close(Decision::Commit, Proof::StaleGeneration),
            Event::RetainClosure => self.retain_closure(),
            Event::RetryRetainedClose => self.retry_retained_close(),
            Event::ActivateDestinationA => self.activate(Destination::A, self.closure_revision),
            Event::ActivateDestinationB => self.activate(Destination::B, self.closure_revision),
            Event::ActivateStaleClosure => self.activate(
                self.selected_destination.unwrap_or(Destination::A),
                self.closure_revision.saturating_sub(1),
            ),
            Event::CrashSource => toggle_down(&mut self.source_online),
            Event::RecoverSource => toggle_up(&mut self.source_online),
            Event::CrashDestination => toggle_down(&mut self.destination_online),
            Event::RecoverDestination => toggle_up(&mut self.destination_online),
            Event::CrashService => self.crash_service(),
            Event::RebindService => toggle_up(&mut self.service_online),
            Event::CrashCoordinator => toggle_down(&mut self.coordinator_online),
            Event::RecoverCoordinator => toggle_up(&mut self.coordinator_online),
        }
    }

    fn register_effect(&mut self) -> Result<ApplyResult, ModelError> {
        if let Err(code) = self.require_source_publication_gate() {
            return rejected(code);
        }
        self.registered_effects = self
            .registered_effects
            .checked_add(1)
            .ok_or_else(|| ModelError::new("effect-count-overflow"))?;
        Ok(ApplyResult::Applied)
    }

    fn commit_effect(&mut self, presented_binding_epoch: u64) -> Result<ApplyResult, ModelError> {
        if presented_binding_epoch != self.binding_epoch {
            return rejected("stale-binding");
        }
        if let Err(code) = self.require_source_publication_gate() {
            return rejected(code);
        }
        if self.committed_effects >= self.registered_effects {
            return rejected("no-registered-effect");
        }
        self.committed_effects += 1;
        Ok(ApplyResult::Applied)
    }

    fn mark_tombstone(&mut self) -> Result<ApplyResult, ModelError> {
        if let Err(code) = self.require_source_publication_gate() {
            return rejected(code);
        }
        if self.unresolved_tombstones >= self.committed_effects {
            return rejected("no-committed-effect");
        }
        self.unresolved_tombstones += 1;
        Ok(ApplyResult::Applied)
    }

    fn source_publish(&mut self) -> Result<ApplyResult, ModelError> {
        if let Err(code) = self.require_source_publication_gate() {
            return rejected(code);
        }
        self.source_state_version = self
            .source_state_version
            .checked_add(1)
            .ok_or_else(|| ModelError::new("source-version-overflow"))?;
        Ok(ApplyResult::Applied)
    }

    fn prepare_intent(
        &mut self,
        destination: Destination,
        expected_owner_epoch: u64,
    ) -> Result<ApplyResult, ModelError> {
        if !self.coordinator_online {
            return rejected("coordinator-offline");
        }
        if expected_owner_epoch != self.owner_epoch {
            return rejected("owner-epoch-mismatch");
        }
        if !matches!(self.phase, Phase::OwnedSource | Phase::SourceThawed) {
            return rejected(if self.selected_destination.is_some() {
                "concurrent-intent"
            } else {
                "invalid-phase"
            });
        }
        if self.owner != Owner::Source
            || self.source_authority != SourceAuthority::Active
            || self.freeze_gate_closed
        {
            return rejected("source-not-active");
        }
        self.phase = Phase::PrepareIntent;
        self.selected_destination = Some(destination);
        self.decision = Decision::Unknown;
        self.observed_decision = Decision::Unknown;
        self.destination_authority = DestinationAuthority::Absent;
        self.destination_prepared = false;
        self.quiesced_committed_effects = 0;
        Ok(ApplyResult::Applied)
    }

    fn begin_freeze(
        &mut self,
        handoff_id: &str,
        expected_owner_epoch: u64,
    ) -> Result<ApplyResult, ModelError> {
        if handoff_id != HANDOFF_ID {
            return rejected("handoff-id-mismatch");
        }
        if expected_owner_epoch != self.owner_epoch {
            return rejected("owner-epoch-mismatch");
        }
        if !self.coordinator_online {
            return rejected("coordinator-offline");
        }
        if self.phase != Phase::PrepareIntent {
            return rejected("invalid-phase");
        }
        self.phase = Phase::Freezing;
        self.source_authority = SourceAuthority::Frozen;
        self.freeze_gate_closed = true;
        self.freeze_generation = self
            .freeze_generation
            .checked_add(1)
            .ok_or_else(|| ModelError::new("freeze-generation-overflow"))?;
        self.snapshot_state_version = Some(self.source_state_version);
        self.frozen_registered_effects = self.registered_effects;
        self.frozen_committed_effects = self.committed_effects;
        self.binding_epoch_at_freeze = Some(self.binding_epoch);
        Ok(ApplyResult::Applied)
    }

    fn quiesce_committed(&mut self) -> Result<ApplyResult, ModelError> {
        if self.phase != Phase::Freezing {
            return rejected("invalid-phase");
        }
        if self.unresolved_tombstones > 0 {
            return rejected("unresolved-tombstone");
        }
        if self.quiesced_committed_effects == self.committed_effects {
            return Ok(ApplyResult::Idempotent);
        }
        self.quiesced_committed_effects = self.committed_effects;
        Ok(ApplyResult::Applied)
    }

    fn issue_freeze_receipt(&mut self) -> Result<ApplyResult, ModelError> {
        if self.phase != Phase::Freezing {
            return rejected("invalid-phase");
        }
        if self.unresolved_tombstones > 0 {
            self.phase = Phase::FrozenBlocked;
            return Ok(ApplyResult::Applied);
        }
        if self.quiesced_committed_effects != self.committed_effects {
            return rejected("committed-effects-not-quiesced");
        }
        self.phase = Phase::FreezeReady;
        Ok(ApplyResult::Applied)
    }

    fn prepare_destination(
        &mut self,
        destination: Destination,
        freeze_generation: u64,
        snapshot_state_version: u64,
    ) -> Result<ApplyResult, ModelError> {
        if !self.destination_online {
            return rejected("destination-offline");
        }
        if self.phase != Phase::FreezeReady {
            return rejected("invalid-phase");
        }
        if Some(destination) != self.selected_destination {
            return rejected("destination-mismatch");
        }
        if freeze_generation != self.freeze_generation {
            return rejected("freeze-generation-mismatch");
        }
        if Some(snapshot_state_version) != self.snapshot_state_version {
            return rejected("snapshot-version-mismatch");
        }
        self.phase = Phase::DestinationPrepared;
        self.destination_prepared = true;
        self.destination_authority = DestinationAuthority::Prepared;
        Ok(ApplyResult::Applied)
    }

    fn seal_prepared(&mut self) -> Result<ApplyResult, ModelError> {
        if !self.coordinator_online {
            return rejected("coordinator-offline");
        }
        if self.phase != Phase::DestinationPrepared {
            return rejected("invalid-phase");
        }
        if !self.destination_prepared
            || self.unresolved_tombstones > 0
            || self.quiesced_committed_effects != self.committed_effects
        {
            return rejected("prepared-bindings-incomplete");
        }
        self.phase = Phase::PreparedFrozen;
        Ok(ApplyResult::Applied)
    }

    fn decide(&mut self, requested: Decision) -> Result<ApplyResult, ModelError> {
        if !self.coordinator_online {
            return rejected("coordinator-offline");
        }
        if self.decision == requested {
            return Ok(ApplyResult::Idempotent);
        }
        if self.decision != Decision::Unknown {
            return rejected("decision-conflict");
        }
        match requested {
            Decision::Commit => {
                if self.phase != Phase::PreparedFrozen {
                    return rejected("prepared-record-required");
                }
                if self.unresolved_tombstones > 0 {
                    return rejected("freeze-blocked");
                }
                self.phase = Phase::CommitDecided;
                self.decision = Decision::Commit;
                self.observed_decision = Decision::Unknown;
                let destination = self
                    .selected_destination
                    .ok_or_else(|| ModelError::new("missing-destination"))?;
                self.owner = destination.into();
                self.owner_epoch = self
                    .owner_epoch
                    .checked_add(1)
                    .ok_or_else(|| ModelError::new("owner-epoch-overflow"))?;
                Ok(ApplyResult::Applied)
            }
            Decision::Abort => {
                if !matches!(
                    self.phase,
                    Phase::PrepareIntent
                        | Phase::Freezing
                        | Phase::FreezeReady
                        | Phase::FrozenBlocked
                        | Phase::DestinationPrepared
                        | Phase::PreparedFrozen
                ) {
                    return rejected("abort-not-available");
                }
                self.phase = Phase::AbortDecided;
                self.decision = Decision::Abort;
                self.observed_decision = Decision::Unknown;
                self.destination_authority = DestinationAuthority::Absent;
                Ok(ApplyResult::Applied)
            }
            Decision::Unknown => rejected("invalid-decision"),
        }
    }

    fn observe_unknown(&mut self) -> Result<ApplyResult, ModelError> {
        if self.observed_decision == Decision::Unknown {
            return Ok(ApplyResult::Idempotent);
        }
        self.observed_decision = Decision::Unknown;
        Ok(ApplyResult::Applied)
    }

    fn query_decision(&mut self) -> Result<ApplyResult, ModelError> {
        if self.decision == Decision::Unknown {
            return rejected("decision-not-found");
        }
        if self.observed_decision == self.decision {
            return Ok(ApplyResult::Idempotent);
        }
        self.observed_decision = self.decision;
        Ok(ApplyResult::Applied)
    }

    fn thaw(
        &mut self,
        receipt_decision: Decision,
        proof: Proof,
    ) -> Result<ApplyResult, ModelError> {
        if let Err(code) = proof.validate() {
            return rejected(code);
        }
        if receipt_decision != Decision::Abort || self.decision == Decision::Commit {
            return rejected("wrong-decision-receipt");
        }
        if self.phase == Phase::SourceThawed && self.decision == Decision::Abort {
            return Ok(ApplyResult::Idempotent);
        }
        if self.phase != Phase::AbortDecided {
            return rejected("invalid-phase");
        }
        if self.observed_decision == Decision::Unknown {
            return rejected("decision-unknown");
        }
        if self.observed_decision != Decision::Abort || self.decision != Decision::Abort {
            return rejected("decision-conflict");
        }
        if !self.source_online {
            return rejected("source-offline");
        }
        self.phase = Phase::SourceThawed;
        self.source_authority = SourceAuthority::Active;
        self.destination_authority = DestinationAuthority::Absent;
        self.freeze_gate_closed = false;
        Ok(ApplyResult::Applied)
    }

    fn close(
        &mut self,
        receipt_decision: Decision,
        proof: Proof,
    ) -> Result<ApplyResult, ModelError> {
        if let Err(code) = proof.validate() {
            return rejected(code);
        }
        if receipt_decision != Decision::Commit {
            return rejected("wrong-decision-receipt");
        }
        if matches!(self.phase, Phase::SourceClosed | Phase::DestinationActive)
            && self.decision == Decision::Commit
        {
            return Ok(ApplyResult::Idempotent);
        }
        if self.phase != Phase::CommitDecided {
            return rejected("invalid-phase");
        }
        if self.observed_decision == Decision::Unknown {
            return rejected("decision-unknown");
        }
        if self.observed_decision != Decision::Commit || self.decision != Decision::Commit {
            return rejected("decision-conflict");
        }
        if !self.source_online {
            return rejected("source-offline");
        }
        self.phase = Phase::SourceClosed;
        self.source_authority = SourceAuthority::Closed;
        self.closure_revision = self
            .closure_revision
            .checked_add(1)
            .ok_or_else(|| ModelError::new("closure-revision-overflow"))?;
        Ok(ApplyResult::Applied)
    }

    fn activate(
        &mut self,
        destination: Destination,
        closure_revision: u64,
    ) -> Result<ApplyResult, ModelError> {
        if self.phase == Phase::DestinationActive
            && Some(destination) == self.selected_destination
            && closure_revision == self.closure_revision
        {
            return Ok(ApplyResult::Idempotent);
        }
        if !self.destination_online {
            return rejected("destination-offline");
        }
        if Some(destination) != self.selected_destination {
            return rejected("destination-mismatch");
        }
        if closure_revision == 0 || closure_revision != self.closure_revision {
            return rejected("closure-revision-mismatch");
        }
        if self.phase != Phase::SourceClosed || self.source_authority != SourceAuthority::Closed {
            return rejected("source-closure-required");
        }
        if self.decision != Decision::Commit {
            return rejected("commit-receipt-required");
        }
        self.phase = Phase::DestinationActive;
        self.destination_authority = DestinationAuthority::Active;
        Ok(ApplyResult::Applied)
    }

    fn retain_closure(&mut self) -> Result<ApplyResult, ModelError> {
        if self.phase == Phase::ClosureRetained {
            return Ok(ApplyResult::Idempotent);
        }
        if self.phase != Phase::CommitDecided {
            return rejected("invalid-phase");
        }
        if self.observed_decision != Decision::Commit || self.decision != Decision::Commit {
            return rejected("commit-receipt-required");
        }
        if !self.source_online {
            return rejected("source-offline");
        }
        self.phase = Phase::ClosureRetained;
        self.closure_revision = self
            .closure_revision
            .checked_add(1)
            .ok_or_else(|| ModelError::new("closure-revision-overflow"))?;
        Ok(ApplyResult::Applied)
    }

    fn retry_retained_close(&mut self) -> Result<ApplyResult, ModelError> {
        if self.phase != Phase::ClosureRetained {
            return rejected("retained-closure-required");
        }
        if self.observed_decision != Decision::Commit || self.decision != Decision::Commit {
            return rejected("commit-receipt-required");
        }
        if !self.source_online {
            return rejected("source-offline");
        }
        self.phase = Phase::SourceClosed;
        self.source_authority = SourceAuthority::Closed;
        self.closure_revision = self
            .closure_revision
            .checked_add(1)
            .ok_or_else(|| ModelError::new("closure-revision-overflow"))?;
        Ok(ApplyResult::Applied)
    }

    fn crash_service(&mut self) -> Result<ApplyResult, ModelError> {
        if !self.service_online {
            return Ok(ApplyResult::Idempotent);
        }
        self.service_online = false;
        self.binding_epoch = self
            .binding_epoch
            .checked_add(1)
            .ok_or_else(|| ModelError::new("binding-epoch-overflow"))?;
        Ok(ApplyResult::Applied)
    }

    fn require_source_publication_gate(&self) -> Result<(), &'static str> {
        if !self.source_online {
            return Err("source-offline");
        }
        if !self.service_online {
            return Err("service-offline");
        }
        if self.source_authority != SourceAuthority::Active {
            return Err("source-authority-fenced");
        }
        if self.freeze_gate_closed {
            return Err("freeze-gate-closed");
        }
        Ok(())
    }

    pub fn check_invariants(&self) -> Result<(), ModelError> {
        if self.source_authority == SourceAuthority::Active
            && self.destination_authority == DestinationAuthority::Active
        {
            return Err(ModelError::new("dual-execution-authority"));
        }
        if self.destination_authority == DestinationAuthority::Active
            && (self.source_authority != SourceAuthority::Closed
                || self.phase != Phase::DestinationActive
                || self.closure_revision == 0)
        {
            return Err(ModelError::new("activation-before-source-closure"));
        }
        if self.decision == Decision::Commit
            && (!self.freeze_gate_closed || self.source_authority == SourceAuthority::Active)
        {
            return Err(ModelError::new("source-publishable-after-commit"));
        }
        if self.decision == Decision::Abort
            && (self.owner != Owner::Source
                || self.destination_authority == DestinationAuthority::Active)
        {
            return Err(ModelError::new("destination-authority-after-abort"));
        }
        if self.freeze_gate_closed
            && (self.registered_effects != self.frozen_registered_effects
                || self.committed_effects != self.frozen_committed_effects)
        {
            return Err(ModelError::new("post-freeze-untracked-effect"));
        }
        if self.freeze_gate_closed
            && self.observed_decision == Decision::Unknown
            && self.source_authority == SourceAuthority::Active
        {
            return Err(ModelError::new("unknown-decision-source-active"));
        }
        if matches!(
            self.phase,
            Phase::PreparedFrozen
                | Phase::CommitDecided
                | Phase::ClosureRetained
                | Phase::SourceClosed
                | Phase::DestinationActive
        ) && (!self.destination_prepared
            || self.snapshot_state_version.is_none()
            || self.freeze_generation == 0
            || self.quiesced_committed_effects != self.committed_effects
            || self.unresolved_tombstones > 0)
        {
            return Err(ModelError::new("incomplete-prepared-binding"));
        }
        if self.decision == Decision::Commit {
            let destination = self
                .selected_destination
                .ok_or_else(|| ModelError::new("commit-without-destination"))?;
            if self.owner != Owner::from(destination) || self.owner_epoch != 2 {
                return Err(ModelError::new("commit-owner-mismatch"));
            }
        }
        if self.phase == Phase::ClosureRetained
            && (self.source_authority != SourceAuthority::Frozen
                || self.destination_authority != DestinationAuthority::Prepared)
        {
            return Err(ModelError::new("retained-closure-authority-leak"));
        }
        Ok(())
    }

    pub fn digest(&self) -> Result<String, ModelError> {
        let bytes = serde_json::to_vec(self)
            .map_err(|error| ModelError::with_detail("state-serialization-failed", error))?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }
}

#[derive(Clone, Copy)]
enum Proof {
    Current,
    StaleGeneration,
    WrongHandoff,
}

impl Proof {
    fn validate(self) -> Result<(), &'static str> {
        match self {
            Self::Current => Ok(()),
            Self::StaleGeneration => Err("freeze-generation-mismatch"),
            Self::WrongHandoff => Err("handoff-id-mismatch"),
        }
    }
}

fn toggle_down(value: &mut bool) -> Result<ApplyResult, ModelError> {
    if !*value {
        return Ok(ApplyResult::Idempotent);
    }
    *value = false;
    Ok(ApplyResult::Applied)
}

fn toggle_up(value: &mut bool) -> Result<ApplyResult, ModelError> {
    if *value {
        return Ok(ApplyResult::Idempotent);
    }
    *value = true;
    Ok(ApplyResult::Applied)
}

fn rejected(code: &str) -> Result<ApplyResult, ModelError> {
    Ok(ApplyResult::Rejected(code.to_owned()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelError {
    code: String,
}

impl ModelError {
    pub fn new(code: impl Into<String>) -> Self {
        Self { code: code.into() }
    }

    fn with_detail(code: &str, detail: impl fmt::Display) -> Self {
        Self::new(format!("{code}: {detail}"))
    }

    pub fn code(&self) -> &str {
        &self.code
    }
}

impl fmt::Display for ModelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.code)
    }
}

impl std::error::Error for ModelError {}
