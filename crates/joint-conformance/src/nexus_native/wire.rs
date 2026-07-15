use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::contract::NativeFreezeContext;
use crate::{ConformanceError, Result, is_sha256, sha256};

const REQUEST_SCHEMA: &str = "nexus.effect-peer.request.v1";
const RESPONSE_SCHEMA: &str = "nexus.effect-peer.response.v1";
const RECEIPT_SCHEMA: &str = "nexus.effect-peer.native-receipt.v1";
const AUTHENTICATION_BOUNDARY: &str = "sha256-integrity-only-not-authenticity";
const MAX_LINE_BYTES: usize = 65_536;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePeerRequest {
    pub schema: String,
    pub request_id: u64,
    pub command: NativePeerCommand,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "operation", content = "body", rename_all = "kebab-case")]
pub enum NativePeerCommand {
    Initialize(NativePeerConfig),
    Register(NativeRegisterEffect),
    Prepare(NativeEffectSelector),
    Commit(NativeCommitEffect),
    Complete(NativeCompleteEffect),
    AcknowledgePublication(NativeEffectSelector),
    Freeze(NativePrepareIntent),
    AbortUncommitted,
    Thaw(NativeOwnershipDecision),
    CloseStep(NativeOwnershipDecision),
    Query,
    Shutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePeerConfig {
    pub scope_id: u64,
    pub scope_generation: u64,
    pub authority_epoch: u64,
    pub binding_epoch: u64,
    pub supervisor_id: u64,
    pub supervisor_generation: u64,
    pub task_id: u64,
    pub task_generation: u64,
    pub credit_class: u16,
    pub credit_limit: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRegisterEffect {
    pub client_effect: u64,
    pub operation_class: u32,
    pub syscall_number: u64,
    pub syscall_arguments: [u64; 6],
    pub credit_units: u64,
    pub publication_required: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeEffectSelector {
    pub client_effect: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCommitEffect {
    pub client_effect: u64,
    pub result: i64,
    pub domain_revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCompleteEffect {
    pub client_effect: u64,
    pub result: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePrepareIntent {
    pub handoff_id: u64,
    pub log_identity: u64,
    pub intent_position: u64,
    pub service_incarnation: u64,
    pub key_identity: u64,
    pub request_digest: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeOwnershipDecision {
    pub handoff_id: u64,
    pub freeze_generation: u64,
    pub log_identity: u64,
    pub decision_position: u64,
    pub service_incarnation: u64,
    pub key_identity: u64,
    pub request_digest: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NativeResponseStatus {
    Ok,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativePeerResponse {
    pub schema: String,
    pub request_id: u64,
    pub status: NativeResponseStatus,
    pub receipt: Option<NativeReceipt>,
    pub error: Option<NativeError>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeError {
    pub code: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeReceipt {
    pub schema: String,
    pub sequence: u64,
    pub kind: NativeReceiptKind,
    pub request_sha256: String,
    pub previous_receipt_sha256: Option<String>,
    pub payload_sha256: String,
    pub authentication_boundary: String,
    pub payload: NativeReceiptPayload,
    pub receipt_sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NativeReceiptKind {
    Initialized,
    EffectRegistered,
    EffectPrepared,
    EffectCommitted,
    EffectCompleted,
    PublicationAcknowledged,
    AdmissionFrozen,
    UncommittedAborted,
    AdmissionThawed,
    ClosureProgress,
    HandoffQuery,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum NativeReceiptPayload {
    Initialized(NativeInitializedPayload),
    EffectRegistered(NativeRegisteredPayload),
    EffectPrepared(NativeEffectSelector),
    EffectCommitted(NativeCommittedPayload),
    EffectCompleted(NativeCompletedPayload),
    PublicationAcknowledged(NativeEffectSelector),
    AdmissionFrozen(NativeFreezePayload),
    UncommittedAborted(NativeAbortProgressPayload),
    AdmissionThawed(NativeThawPayload),
    ClosureProgress(NativeHandoffProgressPayload),
    HandoffQuery(NativeHandoffProgressPayload),
    Shutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeInitializedPayload {
    pub process_id: u32,
    pub boot_incarnation: u64,
    pub config: NativePeerConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRegisteredPayload {
    pub client_effect: u64,
    pub native_effect_id: u64,
    pub native_effect_generation: u64,
    pub authority_epoch: u64,
    pub binding_epoch: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCommittedPayload {
    pub client_effect: u64,
    pub native_effect_id: u64,
    pub commit_sequence: u64,
    pub result: i64,
    pub domain_revision: u64,
    pub registry_replay: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCompletedPayload {
    pub client_effect: u64,
    pub terminal_sequence: u64,
    pub publication_pending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NativeReadiness {
    ReadyToCommit,
    NeedsAbort,
    PublicationPending,
    BlockedRetained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeFreezePayload {
    pub handoff_id: u64,
    pub registry_instance: u64,
    pub boot_incarnation: u64,
    pub scope_id: u64,
    pub scope_generation: u64,
    pub authority_epoch: u64,
    pub binding_epoch: u64,
    pub frozen_scope_revision: u64,
    pub freeze_generation: u64,
    pub cohort_digest: u64,
    pub classification_digest: u64,
    pub cohort_size: usize,
    pub committed_at_freeze: usize,
    pub readiness: NativeReadiness,
}

impl NativeFreezePayload {
    pub const fn context(self) -> NativeFreezeContext {
        NativeFreezeContext {
            registry_instance: self.registry_instance,
            boot_incarnation: self.boot_incarnation,
            scope_id: self.scope_id,
            scope_generation: self.scope_generation,
            authority_epoch: self.authority_epoch,
            binding_epoch: self.binding_epoch,
            frozen_scope_revision: self.frozen_scope_revision,
            freeze_generation: self.freeze_generation,
            cohort_digest: self.cohort_digest,
            classification_digest: self.classification_digest,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeAbortProgressPayload {
    pub aborted: usize,
    pub publication_effects: Vec<u64>,
    pub readiness: NativeReadiness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeThawPayload {
    pub handoff_id: u64,
    pub freeze_generation: u64,
    pub decision_position: u64,
    pub source_recovery_required: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NativeHandoffStatus {
    Frozen,
    Aborted,
    Closing,
    Retained,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeHandoffProgressPayload {
    pub status: NativeHandoffStatus,
    pub readiness: Option<NativeReadiness>,
    pub freeze_generation: u64,
    pub scope_revision: u64,
    pub authority_epoch: u64,
    pub binding_epoch: u64,
    pub live_effects: usize,
    pub pending_publications: usize,
    pub native_effect: Option<u64>,
    pub publication_pending: bool,
    pub terminal_manifest_digest: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawNativeExchange {
    pub request_line: Vec<u8>,
    pub response_line: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MappingDisposition {
    EvidenceOnly,
    FreezeReady,
    FreezeBlocked,
    Thaw,
    ClosureProgress,
    Closure,
    ObservationOnly,
    UnsupportedRebind,
    UnsupportedRetained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeProcessIdentity {
    pub process_id: u32,
    pub boot_incarnation: u64,
    pub registry_instance: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedNativeTranscript {
    pub process: NativeProcessIdentity,
    pub successful_receipts: u64,
    pub last_receipt_sha256: String,
    pub dispositions: Vec<MappingDisposition>,
}

#[derive(Clone)]
struct CachedExchange {
    request: Vec<u8>,
    response: Vec<u8>,
}

#[derive(Clone, Copy)]
struct FrozenBinding {
    intent: NativePrepareIntent,
    freeze: NativeFreezePayload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecisionBranch {
    Abort,
    Commit(NativeOwnershipDecision),
}

#[derive(Clone, Copy)]
struct FrozenValidation {
    binding: FrozenBinding,
    branch: Option<DecisionBranch>,
    last_status: NativeHandoffStatus,
    last_scope_revision: u64,
    retained_latched: bool,
}

pub fn validate_nexus_native_transcript(
    exchanges: &[RawNativeExchange],
) -> Result<ValidatedNativeTranscript> {
    if exchanges.is_empty() {
        return Err(ConformanceError::new("Nexus native transcript is empty"));
    }
    let mut cached = BTreeMap::<u64, CachedExchange>::new();
    let mut next_sequence = 1_u64;
    let mut previous_receipt = None;
    let mut initialized = None;
    let mut frozen = None;
    let mut shutdown = false;
    let mut dispositions = Vec::new();

    for (index, exchange) in exchanges.iter().enumerate() {
        let request_body = canonical_line_body(&exchange.request_line, "request", index)?;
        let response_body = canonical_line_body(&exchange.response_line, "response", index)?;
        let request: NativePeerRequest = strict_json(request_body, "request", index)?;
        let response: NativePeerResponse = strict_json(response_body, "response", index)?;
        if request.schema != REQUEST_SCHEMA || request.request_id == 0 {
            return Err(exchange_error(index, "request schema or ID is invalid"));
        }
        if response.schema != RESPONSE_SCHEMA || response.request_id != request.request_id {
            return Err(exchange_error(index, "response schema or request ID is invalid"));
        }
        let canonical_request = serde_json::to_vec(&request)?;
        let canonical_response = serde_json::to_vec(&response)?;
        if canonical_request != request_body || canonical_response != response_body {
            return Err(exchange_error(index, "line is not canonical compact JSON"));
        }

        if let Some(existing) = cached.get(&request.request_id) {
            if existing.request == canonical_request {
                if existing.response != canonical_response {
                    return Err(exchange_error(index, "exact replay changed response bytes"));
                }
            } else if response.status != NativeResponseStatus::Error
                || response.receipt.is_some()
                || !response.error.as_ref().is_some_and(|error| {
                    error.code == "request-id-conflict" && !error.detail.is_empty()
                })
            {
                return Err(exchange_error(
                    index,
                    "request ID conflict did not fail without a receipt",
                ));
            }
            continue;
        }

        match response.status {
            NativeResponseStatus::Error => {
                let Some(error) = &response.error else {
                    return Err(exchange_error(index, "error response omitted its error"));
                };
                if response.receipt.is_some() || error.code.is_empty() || error.detail.is_empty() {
                    return Err(exchange_error(index, "error response has an invalid shape"));
                }
                if error.code == "request-id-conflict" {
                    return Err(exchange_error(
                        index,
                        "request-id-conflict did not refer to a cached request ID",
                    ));
                }
            }
            NativeResponseStatus::Ok => {
                if shutdown {
                    return Err(exchange_error(index, "successful receipt follows shutdown"));
                }
                if response.error.is_some() {
                    return Err(exchange_error(index, "successful response contains an error"));
                }
                let receipt = response
                    .receipt
                    .as_ref()
                    .ok_or_else(|| exchange_error(index, "successful response omitted receipt"))?;
                validate_receipt(
                    index,
                    &request,
                    receipt,
                    next_sequence,
                    previous_receipt.as_deref(),
                )?;
                let disposition = validate_payload_context(
                    index,
                    &request.command,
                    &receipt.payload,
                    &mut initialized,
                    &mut frozen,
                    &mut shutdown,
                )?;
                dispositions.push(disposition);
                previous_receipt = Some(receipt.receipt_sha256.clone());
                next_sequence = next_sequence
                    .checked_add(1)
                    .ok_or_else(|| exchange_error(index, "receipt sequence overflowed"))?;
            }
        }
        cached.insert(
            request.request_id,
            CachedExchange { request: canonical_request, response: canonical_response },
        );
    }

    let initialized = initialized.ok_or_else(|| {
        ConformanceError::new("Nexus native transcript has no successful initialize receipt")
    })?;
    Ok(ValidatedNativeTranscript {
        process: NativeProcessIdentity {
            process_id: initialized.process_id,
            boot_incarnation: initialized.boot_incarnation,
            registry_instance: frozen.map(|state| state.binding.freeze.registry_instance),
        },
        successful_receipts: next_sequence - 1,
        last_receipt_sha256: previous_receipt.expect("initialize creates one receipt"),
        dispositions,
    })
}

pub fn validate_process_continuity(
    previous: NativeProcessIdentity,
    current: NativeProcessIdentity,
) -> Result<()> {
    let detail = if previous == current {
        "equal native-v1 wire identities do not prove one process lifetime; an external transport/process pin is required"
    } else {
        "native-v1 process replacement or rebind is unsupported; remain frozen and start a new handoff"
    };
    Err(ConformanceError::new(detail))
}

fn canonical_line_body<'a>(line: &'a [u8], label: &str, index: usize) -> Result<&'a [u8]> {
    if line.len() < 2
        || line.len() > MAX_LINE_BYTES
        || line.last() != Some(&b'\n')
        || line[..line.len() - 1].contains(&b'\n')
        || line.contains(&b'\r')
    {
        return Err(exchange_error(index, format!("{label} line is not one bounded LF record")));
    }
    Ok(&line[..line.len() - 1])
}

fn strict_json<'a, T: Deserialize<'a>>(bytes: &'a [u8], label: &str, index: usize) -> Result<T> {
    serde_json::from_slice(bytes)
        .map_err(|error| exchange_error(index, format!("cannot decode strict {label}: {error}")))
}

fn validate_receipt(
    index: usize,
    request: &NativePeerRequest,
    receipt: &NativeReceipt,
    expected_sequence: u64,
    expected_parent: Option<&str>,
) -> Result<()> {
    if receipt.schema != RECEIPT_SCHEMA
        || receipt.sequence != expected_sequence
        || receipt.kind != receipt.payload.receipt_kind()
        || receipt.kind != request.command.receipt_kind()
        || receipt.authentication_boundary != AUTHENTICATION_BOUNDARY
        || !is_sha256(&receipt.request_sha256)
        || !is_sha256(&receipt.payload_sha256)
        || !is_sha256(&receipt.receipt_sha256)
        || receipt.previous_receipt_sha256.as_deref() != expected_parent
        || receipt.previous_receipt_sha256.as_deref().is_some_and(|value| !is_sha256(value))
    {
        return Err(exchange_error(index, "native receipt header or parent chain is invalid"));
    }
    let request_bytes = serde_json::to_vec(request)?;
    let payload_bytes = serde_json::to_vec(&receipt.payload)?;
    if receipt.request_sha256 != sha256(&request_bytes)
        || receipt.payload_sha256 != sha256(&payload_bytes)
    {
        return Err(exchange_error(index, "native request or payload digest mismatch"));
    }
    let digest_input = NativeReceiptDigestInput {
        schema: RECEIPT_SCHEMA,
        sequence: receipt.sequence,
        kind: receipt.kind,
        request_sha256: &receipt.request_sha256,
        previous_receipt_sha256: receipt.previous_receipt_sha256.as_deref(),
        payload_sha256: &receipt.payload_sha256,
        authentication_boundary: AUTHENTICATION_BOUNDARY,
        payload: &receipt.payload,
    };
    if receipt.receipt_sha256 != sha256(&serde_json::to_vec(&digest_input)?) {
        return Err(exchange_error(index, "native receipt digest mismatch"));
    }
    Ok(())
}

fn validate_payload_context(
    index: usize,
    command: &NativePeerCommand,
    payload: &NativeReceiptPayload,
    initialized: &mut Option<NativeInitializedPayload>,
    frozen: &mut Option<FrozenValidation>,
    shutdown: &mut bool,
) -> Result<MappingDisposition> {
    match (command, payload) {
        (NativePeerCommand::Initialize(config), NativeReceiptPayload::Initialized(value)) => {
            if initialized.is_some()
                || value.config != *config
                || !valid_config(*config)
                || value.process_id == 0
                || value.boot_incarnation == 0
            {
                return Err(exchange_error(index, "initialize context is invalid or duplicated"));
            }
            *initialized = Some(*value);
            Ok(MappingDisposition::EvidenceOnly)
        }
        (NativePeerCommand::Register(request), NativeReceiptPayload::EffectRegistered(value)) => {
            let init = require_initialized(index, initialized)?;
            if request.client_effect == 0
                || request.credit_units == 0
                || value.client_effect != request.client_effect
                || value.native_effect_id == 0
                || value.native_effect_generation == 0
                || value.authority_epoch != init.config.authority_epoch
                || value.binding_epoch != init.config.binding_epoch
            {
                return Err(exchange_error(index, "registered effect context is invalid"));
            }
            Ok(MappingDisposition::EvidenceOnly)
        }
        (NativePeerCommand::Prepare(request), NativeReceiptPayload::EffectPrepared(value))
        | (
            NativePeerCommand::AcknowledgePublication(request),
            NativeReceiptPayload::PublicationAcknowledged(value),
        ) => {
            require_initialized(index, initialized)?;
            if request != value || value.client_effect == 0 {
                return Err(exchange_error(index, "effect selector response is mismatched"));
            }
            Ok(MappingDisposition::EvidenceOnly)
        }
        (NativePeerCommand::Commit(request), NativeReceiptPayload::EffectCommitted(value)) => {
            require_initialized(index, initialized)?;
            if request.client_effect == 0
                || value.client_effect != request.client_effect
                || value.result != request.result
                || value.domain_revision != request.domain_revision
                || value.native_effect_id == 0
                || value.commit_sequence == 0
            {
                return Err(exchange_error(index, "committed effect response is mismatched"));
            }
            Ok(MappingDisposition::EvidenceOnly)
        }
        (NativePeerCommand::Complete(request), NativeReceiptPayload::EffectCompleted(value)) => {
            require_initialized(index, initialized)?;
            if request.client_effect == 0
                || value.client_effect != request.client_effect
                || value.terminal_sequence == 0
            {
                return Err(exchange_error(index, "completed effect response is mismatched"));
            }
            Ok(MappingDisposition::EvidenceOnly)
        }
        (NativePeerCommand::Freeze(intent), NativeReceiptPayload::AdmissionFrozen(value)) => {
            let init = require_initialized(index, initialized)?;
            if frozen.is_some()
                || !valid_intent(*intent)
                || value.handoff_id != intent.handoff_id
                || value.boot_incarnation != init.boot_incarnation
                || value.scope_id != init.config.scope_id
                || value.scope_generation != init.config.scope_generation
                || value.authority_epoch != init.config.authority_epoch
                || value.binding_epoch != init.config.binding_epoch
                || value.registry_instance == 0
                || value.frozen_scope_revision == 0
                || value.freeze_generation == 0
                || value.cohort_digest == 0
                || value.classification_digest == 0
                || value.committed_at_freeze > value.cohort_size
            {
                return Err(exchange_error(index, "freeze context is invalid or rebound"));
            }
            *frozen = Some(FrozenValidation {
                binding: FrozenBinding { intent: *intent, freeze: *value },
                branch: None,
                last_status: NativeHandoffStatus::Frozen,
                last_scope_revision: value.frozen_scope_revision,
                retained_latched: false,
            });
            Ok(match value.readiness {
                NativeReadiness::ReadyToCommit => MappingDisposition::FreezeReady,
                NativeReadiness::NeedsAbort
                | NativeReadiness::PublicationPending
                | NativeReadiness::BlockedRetained => MappingDisposition::FreezeBlocked,
            })
        }
        (NativePeerCommand::AbortUncommitted, NativeReceiptPayload::UncommittedAborted(value)) => {
            let state = require_frozen(index, frozen)?;
            let unique = value.publication_effects.iter().copied().collect::<BTreeSet<_>>();
            if state.last_status != NativeHandoffStatus::Frozen
                || matches!(state.branch, Some(DecisionBranch::Abort))
                || value.publication_effects.contains(&0)
                || unique.len() != value.publication_effects.len()
                || value.publication_effects.len() > value.aborted
            {
                return Err(exchange_error(index, "abort progress contains invalid effects"));
            }
            Ok(MappingDisposition::EvidenceOnly)
        }
        (NativePeerCommand::Thaw(decision), NativeReceiptPayload::AdmissionThawed(value)) => {
            let state = require_frozen(index, frozen)?;
            validate_decision(index, *decision, state.binding)?;
            if state.branch.is_some()
                || state.last_status != NativeHandoffStatus::Frozen
                || value.handoff_id != decision.handoff_id
                || value.freeze_generation != decision.freeze_generation
                || value.decision_position != decision.decision_position
            {
                return Err(exchange_error(index, "thaw response is not decision-bound"));
            }
            state.branch = Some(DecisionBranch::Abort);
            state.last_status = NativeHandoffStatus::Aborted;
            Ok(if value.source_recovery_required {
                MappingDisposition::UnsupportedRebind
            } else {
                MappingDisposition::Thaw
            })
        }
        (NativePeerCommand::CloseStep(decision), NativeReceiptPayload::ClosureProgress(value)) => {
            let state = require_frozen(index, frozen)?;
            validate_decision(index, *decision, state.binding)?;
            match state.branch {
                None => state.branch = Some(DecisionBranch::Commit(*decision)),
                Some(DecisionBranch::Commit(existing)) if existing == *decision => {}
                Some(DecisionBranch::Commit(_)) => {
                    return Err(exchange_error(index, "ownership commit decision changed"));
                }
                Some(DecisionBranch::Abort) => {
                    return Err(exchange_error(index, "close follows the abort/thaw branch"));
                }
            }
            validate_progress(index, value, state, true)
        }
        (NativePeerCommand::Query, NativeReceiptPayload::HandoffQuery(value)) => {
            let state = require_frozen(index, frozen)?;
            validate_progress(index, value, state, false)
        }
        (NativePeerCommand::Shutdown, NativeReceiptPayload::Shutdown) => {
            require_initialized(index, initialized)?;
            *shutdown = true;
            Ok(MappingDisposition::EvidenceOnly)
        }
        _ => {
            Err(exchange_error(index, "native command and receipt payload kinds do not correspond"))
        }
    }
}

fn validate_progress(
    index: usize,
    value: &NativeHandoffProgressPayload,
    state: &mut FrozenValidation,
    close_step: bool,
) -> Result<MappingDisposition> {
    let binding = state.binding;
    if value.freeze_generation != binding.freeze.freeze_generation
        || value.scope_revision == 0
        || value.scope_revision < state.last_scope_revision
        || value.binding_epoch != binding.freeze.binding_epoch
        || value.native_effect == Some(0)
    {
        return Err(exchange_error(index, "handoff progress context is invalid"));
    }
    let original_authority = binding.freeze.authority_epoch;
    let closed_authority = original_authority
        .checked_add(1)
        .ok_or_else(|| exchange_error(index, "closed authority epoch overflowed"))?;
    let expected_authority = match value.status {
        NativeHandoffStatus::Frozen | NativeHandoffStatus::Aborted => original_authority,
        NativeHandoffStatus::Closing
        | NativeHandoffStatus::Retained
        | NativeHandoffStatus::Closed => closed_authority,
    };
    if value.authority_epoch != expected_authority
        || (matches!(
            value.status,
            NativeHandoffStatus::Closing
                | NativeHandoffStatus::Retained
                | NativeHandoffStatus::Closed
        ) && value.scope_revision <= binding.freeze.frozen_scope_revision)
    {
        return Err(exchange_error(index, "handoff progress authority or revision is invalid"));
    }
    validate_status_transition(index, state, value.status)?;
    let disposition = match value.status {
        NativeHandoffStatus::Frozen => {
            if matches!(state.branch, Some(DecisionBranch::Abort))
                || value.readiness.is_none()
                || value.native_effect.is_some()
                || value.publication_pending
                || value.terminal_manifest_digest.is_some()
                || close_step && matches!(value.readiness, Some(NativeReadiness::ReadyToCommit))
                || matches!(value.readiness, Some(NativeReadiness::ReadyToCommit))
                    && value.pending_publications != 0
                || matches!(value.readiness, Some(NativeReadiness::PublicationPending))
                    && value.pending_publications == 0
            {
                return Err(exchange_error(index, "frozen progress has an invalid shape"));
            }
            MappingDisposition::ObservationOnly
        }
        NativeHandoffStatus::Aborted => {
            if !matches!(state.branch, Some(DecisionBranch::Abort))
                || value.readiness.is_some()
                || value.native_effect.is_some()
                || value.publication_pending
                || value.terminal_manifest_digest.is_some()
            {
                return Err(exchange_error(index, "aborted progress has an invalid shape"));
            }
            MappingDisposition::ObservationOnly
        }
        NativeHandoffStatus::Closing => {
            if !matches!(state.branch, Some(DecisionBranch::Commit(_)))
                || value.readiness.is_some()
                || value.terminal_manifest_digest.is_some()
                || (!close_step && (value.native_effect.is_some() || value.publication_pending))
                || (value.publication_pending
                    && (value.native_effect.is_none() || value.pending_publications == 0))
            {
                return Err(exchange_error(index, "closing progress has an invalid shape"));
            }
            if close_step {
                MappingDisposition::ClosureProgress
            } else {
                MappingDisposition::ObservationOnly
            }
        }
        NativeHandoffStatus::Closed => {
            if !matches!(state.branch, Some(DecisionBranch::Commit(_)))
                || value.readiness.is_some()
                || value.live_effects != 0
                || value.pending_publications != 0
                || value.native_effect.is_some()
                || value.publication_pending
                || value.terminal_manifest_digest.is_none_or(|digest| digest == 0)
                || state.retained_latched
            {
                return Err(exchange_error(index, "closed progress is not terminally bound"));
            }
            if close_step {
                MappingDisposition::Closure
            } else {
                MappingDisposition::ObservationOnly
            }
        }
        NativeHandoffStatus::Retained => {
            if !matches!(state.branch, Some(DecisionBranch::Commit(_)))
                || value.readiness.is_some()
                || value.native_effect.is_some()
                || value.publication_pending
                || value.terminal_manifest_digest.is_some()
            {
                return Err(exchange_error(index, "retained progress has an invalid shape"));
            }
            state.retained_latched = true;
            MappingDisposition::UnsupportedRetained
        }
    };
    state.last_status = value.status;
    state.last_scope_revision = value.scope_revision;
    Ok(disposition)
}

fn validate_status_transition(
    index: usize,
    state: &FrozenValidation,
    next: NativeHandoffStatus,
) -> Result<()> {
    let valid = match state.last_status {
        NativeHandoffStatus::Frozen => matches!(
            next,
            NativeHandoffStatus::Frozen
                | NativeHandoffStatus::Aborted
                | NativeHandoffStatus::Closing
                | NativeHandoffStatus::Retained
                | NativeHandoffStatus::Closed
        ),
        NativeHandoffStatus::Aborted => next == NativeHandoffStatus::Aborted,
        NativeHandoffStatus::Closing => matches!(
            next,
            NativeHandoffStatus::Closing
                | NativeHandoffStatus::Retained
                | NativeHandoffStatus::Closed
        ),
        NativeHandoffStatus::Retained => next == NativeHandoffStatus::Retained,
        NativeHandoffStatus::Closed => next == NativeHandoffStatus::Closed,
    };
    if !valid {
        return Err(exchange_error(index, "handoff status regressed or changed branch"));
    }
    Ok(())
}

fn validate_decision(
    index: usize,
    decision: NativeOwnershipDecision,
    binding: FrozenBinding,
) -> Result<()> {
    if decision.handoff_id != binding.intent.handoff_id
        || decision.freeze_generation != binding.freeze.freeze_generation
        || decision.log_identity != binding.intent.log_identity
        || decision.decision_position <= binding.intent.intent_position
        || decision.service_incarnation != binding.intent.service_incarnation
        || decision.key_identity != binding.intent.key_identity
        || decision.request_digest != binding.intent.request_digest
    {
        return Err(exchange_error(index, "ownership decision projection is mismatched"));
    }
    Ok(())
}

fn valid_config(config: NativePeerConfig) -> bool {
    config.scope_id != 0
        && config.scope_generation != 0
        && config.authority_epoch != 0
        && config.binding_epoch != 0
        && config.supervisor_id != 0
        && config.supervisor_generation != 0
        && config.task_id != 0
        && config.task_generation != 0
        && config.credit_class != 0
        && config.credit_limit != 0
}

fn valid_intent(intent: NativePrepareIntent) -> bool {
    intent.handoff_id != 0
        && intent.log_identity != 0
        && intent.intent_position != 0
        && intent.service_incarnation != 0
        && intent.key_identity != 0
        && intent.request_digest != 0
}

fn require_initialized(
    index: usize,
    initialized: &Option<NativeInitializedPayload>,
) -> Result<NativeInitializedPayload> {
    initialized.ok_or_else(|| exchange_error(index, "native command precedes initialize"))
}

fn require_frozen(
    index: usize,
    frozen: &mut Option<FrozenValidation>,
) -> Result<&mut FrozenValidation> {
    frozen.as_mut().ok_or_else(|| exchange_error(index, "native command precedes freeze"))
}

fn exchange_error(index: usize, detail: impl std::fmt::Display) -> ConformanceError {
    ConformanceError::new(format!("Nexus native exchange {index}: {detail}"))
}

impl NativePeerCommand {
    const fn receipt_kind(&self) -> NativeReceiptKind {
        match self {
            Self::Initialize(_) => NativeReceiptKind::Initialized,
            Self::Register(_) => NativeReceiptKind::EffectRegistered,
            Self::Prepare(_) => NativeReceiptKind::EffectPrepared,
            Self::Commit(_) => NativeReceiptKind::EffectCommitted,
            Self::Complete(_) => NativeReceiptKind::EffectCompleted,
            Self::AcknowledgePublication(_) => NativeReceiptKind::PublicationAcknowledged,
            Self::Freeze(_) => NativeReceiptKind::AdmissionFrozen,
            Self::AbortUncommitted => NativeReceiptKind::UncommittedAborted,
            Self::Thaw(_) => NativeReceiptKind::AdmissionThawed,
            Self::CloseStep(_) => NativeReceiptKind::ClosureProgress,
            Self::Query => NativeReceiptKind::HandoffQuery,
            Self::Shutdown => NativeReceiptKind::Shutdown,
        }
    }
}

impl NativeReceiptPayload {
    const fn receipt_kind(&self) -> NativeReceiptKind {
        match self {
            Self::Initialized(_) => NativeReceiptKind::Initialized,
            Self::EffectRegistered(_) => NativeReceiptKind::EffectRegistered,
            Self::EffectPrepared(_) => NativeReceiptKind::EffectPrepared,
            Self::EffectCommitted(_) => NativeReceiptKind::EffectCommitted,
            Self::EffectCompleted(_) => NativeReceiptKind::EffectCompleted,
            Self::PublicationAcknowledged(_) => NativeReceiptKind::PublicationAcknowledged,
            Self::AdmissionFrozen(_) => NativeReceiptKind::AdmissionFrozen,
            Self::UncommittedAborted(_) => NativeReceiptKind::UncommittedAborted,
            Self::AdmissionThawed(_) => NativeReceiptKind::AdmissionThawed,
            Self::ClosureProgress(_) => NativeReceiptKind::ClosureProgress,
            Self::HandoffQuery(_) => NativeReceiptKind::HandoffQuery,
            Self::Shutdown => NativeReceiptKind::Shutdown,
        }
    }
}

#[derive(Serialize)]
struct NativeReceiptDigestInput<'a> {
    schema: &'static str,
    sequence: u64,
    kind: NativeReceiptKind,
    request_sha256: &'a str,
    previous_receipt_sha256: Option<&'a str>,
    payload_sha256: &'a str,
    authentication_boundary: &'static str,
    payload: &'a NativeReceiptPayload,
}
