// SPDX-License-Identifier: Apache-2.0

//! Executable, candidate-only transcript oracle for the current Nexus
//! effect-peer native-v1 wire pinned by mapping v2.
//!
//! This verifier establishes canonical JSON, receipt-chain, binding, recovery,
//! publication, and ownership-input relationships. It does not authenticate a
//! Nexus process and it does not qualify a neutral projection or adapter.

use std::collections::{BTreeMap, BTreeSet};

use super::current_effect_peer_wire_v1 as current;
use crate::{ConformanceError, is_sha256};

const MAX_LINE_BYTES: usize = 1024 * 1024;

/// One canonical request/response frame pair, excluding the transport LF.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentEffectPeerV1RawExchange {
    pub request: Vec<u8>,
    pub response: Vec<u8>,
}

/// The neutral ownership branch whose receipt must be verified externally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeutralOwnershipBranch {
    Prepare,
    Abort,
    Commit,
}

/// Native identity fields which an external neutral-receipt verifier must bind.
///
/// This value is not itself an ownership receipt and carries no `verified`
/// boolean. Only a caller-supplied verifier can establish the neutral receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeutralOwnershipReceiptBinding {
    pub branch: NeutralOwnershipBranch,
    pub handoff_id: u64,
    pub freeze_generation: Option<u64>,
    pub log_identity: u64,
    pub position: u64,
    pub service_incarnation: u64,
    pub key_identity: u64,
    pub request_digest: u64,
}

/// Boundary to the independent ownership service's neutral receipt verifier.
pub trait NeutralOwnershipReceiptVerifier {
    fn verify_neutral_ownership_receipt(
        &self,
        binding: NeutralOwnershipReceiptBinding,
    ) -> std::result::Result<(), String>;
}

/// Candidate-only interpretation of an accepted current-wire exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrentEffectPeerV1Disposition {
    AdapterLocalEvidence,
    AdapterLocalObservation,
    ExactReplay,
    NativeError,
    CandidateFreezeRequiresNeutralManifest,
    CandidateThaw,
    ThawRequiresSourceRecovery,
    CandidateClosureProgressRequiresNeutralManifest,
    CandidateClosureRequiresNeutralManifest,
    RetainedUnsupported,
}

/// Summary produced only after the whole transcript validates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentEffectPeerV1TranscriptReport {
    pub status: &'static str,
    pub exchanges: usize,
    pub successful_receipts: usize,
    pub native_errors: usize,
    pub exact_replays: usize,
    pub last_receipt_sha256: Option<String>,
    pub dispositions: Vec<CurrentEffectPeerV1Disposition>,
}

#[derive(Clone, Debug)]
struct CachedExchange {
    request: Vec<u8>,
    response: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
struct EffectState {
    native_effect_id: u64,
    native_effect_generation: u64,
    binding_epoch: u64,
    publication_required: bool,
    prepared: bool,
    committed: Option<(i64, u64)>,
    terminal: bool,
}

#[derive(Clone, Debug)]
struct CrashState {
    crashed_binding_epoch: u64,
    cohort: BTreeSet<(u64, u64, u64, u64)>,
}

#[derive(Clone, Copy, Debug)]
struct FreezeState {
    intent: current::NativePrepareIntent,
    payload: current::FreezePayload,
    freeze_generation: u64,
    frozen_scope_revision: u64,
    admission_frozen: bool,
}

#[derive(Default)]
struct ValidationState {
    config: Option<current::PeerConfig>,
    boot_incarnation: Option<u64>,
    supervisor: Option<(u64, u64)>,
    current_binding: Option<u64>,
    effects: BTreeMap<u64, EffectState>,
    native_effects: BTreeSet<(u64, u64)>,
    pending_publications: BTreeSet<u64>,
    crash: Option<CrashState>,
    freeze: Option<FreezeState>,
    last_scope_revision: Option<u64>,
    closed: bool,
    shutdown: bool,
}

/// Validate source-derived current Nexus native-v1 request/response frames.
///
/// The accepted result remains `candidate-unqualified`: this local oracle does
/// not execute the pinned Nexus process, recompute its exported canonical
/// corpus, authenticate it, or establish the neutral manifest.
pub fn validate_current_nexus_effect_peer_v1_transcript(
    exchanges: &[CurrentEffectPeerV1RawExchange],
    ownership: &dyn NeutralOwnershipReceiptVerifier,
) -> std::result::Result<CurrentEffectPeerV1TranscriptReport, ConformanceError> {
    // Do not expose a semantic-only codec path: every public transcript
    // validation first verifies the exact mapping/freeze bytes and their
    // neutral/historical/current cross-bindings.
    super::effect_peer_mapping_v2::load_verified_nexus_effect_peer_mapping_v2()?;
    let mut state = ValidationState::default();
    let mut cache = BTreeMap::<u64, CachedExchange>::new();
    let mut next_sequence = 0_u64;
    let mut previous_receipt = None::<String>;
    let mut successful_receipts = 0_usize;
    let mut native_errors = 0_usize;
    let mut exact_replays = 0_usize;
    let mut dispositions = Vec::with_capacity(exchanges.len());

    for (index, exchange) in exchanges.iter().enumerate() {
        let exchange_number = index + 1;
        ensure_line(exchange_number, "request", &exchange.request)?;
        ensure_line(exchange_number, "response", &exchange.response)?;
        let request: current::PeerRequest = serde_json::from_slice(&exchange.request)
            .map_err(|error| failure(exchange_number, format!("request shape: {error}")))?;
        let canonical_request = current::canonical_request_bytes(&request)
            .map_err(|error| failure(exchange_number, format!("request encoding: {error}")))?;
        if canonical_request != exchange.request {
            return Err(failure(
                exchange_number,
                "request is not exact compact serde-field-order JSON",
            ));
        }
        let response: current::PeerResponse = serde_json::from_slice(&exchange.response)
            .map_err(|error| failure(exchange_number, format!("response shape: {error}")))?;
        let canonical_response = serde_json::to_vec(&response)
            .map_err(|error| failure(exchange_number, format!("response encoding: {error}")))?;
        if canonical_response != exchange.response {
            return Err(failure(
                exchange_number,
                "response is not exact compact serde-field-order JSON",
            ));
        }
        validate_response_envelope(exchange_number, request.request_id, &response)?;

        if let Some(cached) = cache.get(&request.request_id) {
            if cached.request == canonical_request {
                if cached.response != canonical_response {
                    return Err(failure(
                        exchange_number,
                        "exact request replay did not return byte-identical cached response",
                    ));
                }
                exact_replays += 1;
                dispositions.push(CurrentEffectPeerV1Disposition::ExactReplay);
                continue;
            }
            validate_error_shape(exchange_number, &response)?;
            if response.error.as_ref().map(|error| error.code.as_str())
                != Some("request-id-conflict")
            {
                return Err(failure(
                    exchange_number,
                    "request-ID reuse with different canonical bytes must be request-id-conflict",
                ));
            }
            native_errors += 1;
            dispositions.push(CurrentEffectPeerV1Disposition::NativeError);
            continue;
        }

        if request.schema != current::REQUEST_SCHEMA {
            require_error_code(exchange_number, &response, "schema-mismatch")?;
            cache_exchange(&mut cache, request.request_id, canonical_request, canonical_response);
            native_errors += 1;
            dispositions.push(CurrentEffectPeerV1Disposition::NativeError);
            continue;
        }
        if request.request_id == 0 {
            require_error_code(exchange_number, &response, "invalid-request")?;
            cache_exchange(&mut cache, request.request_id, canonical_request, canonical_response);
            native_errors += 1;
            dispositions.push(CurrentEffectPeerV1Disposition::NativeError);
            continue;
        }
        if state.shutdown {
            require_error_code(exchange_number, &response, "peer-shutdown")?;
            cache_exchange(&mut cache, request.request_id, canonical_request, canonical_response);
            native_errors += 1;
            dispositions.push(CurrentEffectPeerV1Disposition::NativeError);
            continue;
        }

        let stale = stale_binding_expected(&state, &request.command);
        if response.status == current::ResponseStatus::Error {
            validate_error_shape(exchange_number, &response)?;
            let stale_code =
                response.error.as_ref().is_some_and(|error| error.code == "stale-binding");
            if stale != stale_code {
                return Err(failure(
                    exchange_number,
                    "stale-binding response does not match the current binding/service context",
                ));
            }
            cache_exchange(&mut cache, request.request_id, canonical_request, canonical_response);
            native_errors += 1;
            dispositions.push(CurrentEffectPeerV1Disposition::NativeError);
            continue;
        }
        if stale {
            return Err(failure(
                exchange_number,
                "stale binding/service selector was accepted successfully",
            ));
        }

        let receipt = validate_success_receipt(
            exchange_number,
            &request,
            &response,
            next_sequence,
            previous_receipt.as_deref(),
        )?;
        let disposition = apply_success(
            exchange_number,
            &mut state,
            &request.command,
            &receipt.payload,
            ownership,
        )?;
        next_sequence = receipt.sequence;
        previous_receipt = Some(receipt.receipt_sha256.clone());
        successful_receipts += 1;
        dispositions.push(disposition);
        cache_exchange(&mut cache, request.request_id, canonical_request, canonical_response);
    }

    Ok(CurrentEffectPeerV1TranscriptReport {
        status: "candidate-unqualified-local-transcript-validation",
        exchanges: exchanges.len(),
        successful_receipts,
        native_errors,
        exact_replays,
        last_receipt_sha256: previous_receipt,
        dispositions,
    })
}

fn ensure_line(
    exchange: usize,
    label: &str,
    bytes: &[u8],
) -> std::result::Result<(), ConformanceError> {
    if bytes.is_empty() || bytes.len() > MAX_LINE_BYTES {
        return Err(failure(
            exchange,
            format!("{label} frame must contain 1..={MAX_LINE_BYTES} bytes"),
        ));
    }
    if bytes.iter().any(|byte| matches!(byte, b'\n' | b'\r')) {
        return Err(failure(
            exchange,
            format!("{label} frame must exclude the transport line terminator"),
        ));
    }
    Ok(())
}

fn validate_response_envelope(
    exchange: usize,
    request_id: u64,
    response: &current::PeerResponse,
) -> std::result::Result<(), ConformanceError> {
    if response.schema != current::RESPONSE_SCHEMA {
        return Err(failure(exchange, "response schema mismatch"));
    }
    if response.request_id != request_id {
        return Err(failure(exchange, "response request_id does not echo request"));
    }
    Ok(())
}

fn validate_error_shape(
    exchange: usize,
    response: &current::PeerResponse,
) -> std::result::Result<(), ConformanceError> {
    if response.status != current::ResponseStatus::Error
        || response.receipt.is_some()
        || response.error.is_none()
    {
        return Err(failure(exchange, "error response must contain error and no receipt"));
    }
    let error = response.error.as_ref().expect("checked above");
    if error.code.is_empty() || error.detail.is_empty() {
        return Err(failure(exchange, "native error code/detail must be nonempty"));
    }
    Ok(())
}

fn require_error_code(
    exchange: usize,
    response: &current::PeerResponse,
    code: &str,
) -> std::result::Result<(), ConformanceError> {
    validate_error_shape(exchange, response)?;
    if response.error.as_ref().map(|error| error.code.as_str()) != Some(code) {
        return Err(failure(exchange, format!("expected native error code {code}")));
    }
    Ok(())
}

fn validate_success_receipt<'a>(
    exchange: usize,
    request: &current::PeerRequest,
    response: &'a current::PeerResponse,
    previous_sequence: u64,
    previous_receipt: Option<&str>,
) -> std::result::Result<&'a current::NativeReceipt, ConformanceError> {
    if response.status != current::ResponseStatus::Ok
        || response.error.is_some()
        || response.receipt.is_none()
    {
        return Err(failure(exchange, "successful response must contain one receipt and no error"));
    }
    let receipt = response.receipt.as_ref().expect("checked above");
    if receipt.schema != current::RECEIPT_SCHEMA
        || receipt.authentication_boundary != current::AUTHENTICATION_BOUNDARY
    {
        return Err(failure(exchange, "receipt schema/authentication boundary mismatch"));
    }
    let expected_sequence = previous_sequence
        .checked_add(1)
        .ok_or_else(|| failure(exchange, "receipt sequence overflow"))?;
    if receipt.sequence != expected_sequence {
        return Err(failure(exchange, "receipt sequence is not contiguous"));
    }
    if receipt.previous_receipt_sha256.as_deref() != previous_receipt {
        return Err(failure(exchange, "receipt parent digest mismatch"));
    }
    if receipt.kind != request.command.receipt_kind()
        || receipt.kind != receipt.payload.receipt_kind()
    {
        return Err(failure(exchange, "command, receipt kind, and payload kind do not pair"));
    }
    let request_sha = current::request_sha256(request)
        .map_err(|error| failure(exchange, format!("request digest: {error}")))?;
    if receipt.request_sha256 != request_sha {
        return Err(failure(exchange, "receipt request digest mismatch"));
    }
    if !is_sha256(&receipt.payload_sha256) || !is_sha256(&receipt.receipt_sha256) {
        return Err(failure(exchange, "receipt digest is not lowercase SHA-256"));
    }
    let recomputed = current::NativeReceipt::new(
        receipt.sequence,
        receipt.request_sha256.clone(),
        receipt.previous_receipt_sha256.clone(),
        receipt.payload.clone(),
    )
    .map_err(|error| failure(exchange, format!("receipt recomputation: {error}")))?;
    if &recomputed != receipt {
        return Err(failure(exchange, "payload or receipt digest mismatch"));
    }
    Ok(receipt)
}

fn stale_binding_expected(state: &ValidationState, command: &current::PeerCommand) -> bool {
    let Some(binding) = state.current_binding else {
        return false;
    };
    match command {
        current::PeerCommand::Prepare(selector)
        | current::PeerCommand::AcknowledgePublication(selector) => {
            selector.binding_epoch != 0 && selector.binding_epoch != binding
        }
        current::PeerCommand::Commit(request) => {
            request.binding_epoch != 0 && request.binding_epoch != binding
        }
        current::PeerCommand::Complete(request) => {
            request.binding_epoch != 0 && request.binding_epoch != binding
        }
        current::PeerCommand::CrashService(request) => {
            request.binding_epoch != 0
                && request.supervisor_id != 0
                && request.supervisor_generation != 0
                && (request.binding_epoch != binding
                    || state.supervisor
                        != Some((request.supervisor_id, request.supervisor_generation)))
        }
        current::PeerCommand::RebindService(request) => {
            request.crashed_binding_epoch != 0
                && request.replacement_supervisor_id != 0
                && request.replacement_supervisor_generation != 0
                && (request.crashed_binding_epoch != binding || state.crash.is_none())
        }
        _ => false,
    }
}

fn apply_success(
    exchange: usize,
    state: &mut ValidationState,
    command: &current::PeerCommand,
    payload: &current::NativeReceiptPayload,
    ownership: &dyn NeutralOwnershipReceiptVerifier,
) -> std::result::Result<CurrentEffectPeerV1Disposition, ConformanceError> {
    match (command, payload) {
        (
            current::PeerCommand::Initialize(config),
            current::NativeReceiptPayload::Initialized(value),
        ) => {
            validate_initialize(exchange, state, *config, value)?;
        }
        (
            current::PeerCommand::Register(request),
            current::NativeReceiptPayload::EffectRegistered(value),
        ) => {
            validate_register(exchange, state, request, value)?;
        }
        (
            current::PeerCommand::Prepare(selector),
            current::NativeReceiptPayload::EffectPrepared(value),
        ) => {
            require_active_effect(exchange, state, selector.client_effect, selector.binding_epoch)?;
            require_admission_open(exchange, state)?;
            if selector != value {
                return Err(failure(exchange, "prepare receipt does not echo selector"));
            }
            state.effects.get_mut(&selector.client_effect).expect("required above").prepared = true;
        }
        (
            current::PeerCommand::Commit(request),
            current::NativeReceiptPayload::EffectCommitted(value),
        ) => {
            validate_commit(exchange, state, request, value)?;
        }
        (
            current::PeerCommand::Complete(request),
            current::NativeReceiptPayload::EffectCompleted(value),
        ) => {
            validate_complete(exchange, state, request, value)?;
        }
        (
            current::PeerCommand::AcknowledgePublication(selector),
            current::NativeReceiptPayload::PublicationAcknowledged(value),
        ) => {
            require_active_effect(exchange, state, selector.client_effect, selector.binding_epoch)?;
            if selector != value || !state.pending_publications.remove(&selector.client_effect) {
                return Err(failure(
                    exchange,
                    "publication ACK does not clear an exact pending ticket",
                ));
            }
        }
        (
            current::PeerCommand::CrashService(request),
            current::NativeReceiptPayload::ServiceCrashed(value),
        ) => {
            validate_crash(exchange, state, request, value)?;
        }
        (
            current::PeerCommand::RebindService(request),
            current::NativeReceiptPayload::ServiceRebound(value),
        ) => {
            validate_rebind(exchange, state, request, value)?;
        }
        (
            current::PeerCommand::Freeze(intent),
            current::NativeReceiptPayload::AdmissionFrozen(value),
        ) => {
            validate_freeze(exchange, state, *intent, value, ownership)?;
            return Ok(CurrentEffectPeerV1Disposition::CandidateFreezeRequiresNeutralManifest);
        }
        (
            current::PeerCommand::AbortUncommitted,
            current::NativeReceiptPayload::UncommittedAborted(value),
        ) => {
            validate_abort_uncommitted(exchange, state, value)?;
        }
        (
            current::PeerCommand::Thaw(decision),
            current::NativeReceiptPayload::AdmissionThawed(value),
        ) => {
            validate_thaw(exchange, state, *decision, value, ownership)?;
            return Ok(if value.source_recovery_required {
                CurrentEffectPeerV1Disposition::ThawRequiresSourceRecovery
            } else {
                CurrentEffectPeerV1Disposition::CandidateThaw
            });
        }
        (
            current::PeerCommand::CloseStep(decision),
            current::NativeReceiptPayload::ClosureProgress(value),
        ) => {
            validate_decision(
                exchange,
                state,
                *decision,
                NeutralOwnershipBranch::Commit,
                ownership,
            )?;
            validate_progress(exchange, state, value, true)?;
            return Ok(match value.status {
                current::NativeHandoffStatus::Closing => {
                    CurrentEffectPeerV1Disposition::CandidateClosureProgressRequiresNeutralManifest
                }
                current::NativeHandoffStatus::Closed => {
                    CurrentEffectPeerV1Disposition::CandidateClosureRequiresNeutralManifest
                }
                current::NativeHandoffStatus::Retained => {
                    CurrentEffectPeerV1Disposition::RetainedUnsupported
                }
                current::NativeHandoffStatus::Frozen | current::NativeHandoffStatus::Aborted => {
                    CurrentEffectPeerV1Disposition::AdapterLocalEvidence
                }
            });
        }
        (current::PeerCommand::Query, current::NativeReceiptPayload::HandoffQuery(value)) => {
            validate_progress(exchange, state, value, false)?;
            return Ok(CurrentEffectPeerV1Disposition::AdapterLocalObservation);
        }
        (current::PeerCommand::Shutdown, current::NativeReceiptPayload::Shutdown) => {
            state.shutdown = true;
        }
        _ => return Err(failure(exchange, "command/payload pairing mismatch")),
    }
    Ok(CurrentEffectPeerV1Disposition::AdapterLocalEvidence)
}

fn validate_initialize(
    exchange: usize,
    state: &mut ValidationState,
    config: current::PeerConfig,
    value: &current::InitializedPayload,
) -> std::result::Result<(), ConformanceError> {
    if state.config.is_some() {
        return Err(failure(exchange, "successful initialize repeated"));
    }
    let nonzero = [
        config.scope_id,
        config.scope_generation,
        config.authority_epoch,
        config.binding_epoch,
        config.supervisor_id,
        config.supervisor_generation,
        config.task_id,
        config.task_generation,
        u64::from(config.credit_class),
        config.credit_limit,
        u64::from(value.process_id),
        value.boot_incarnation,
    ];
    if nonzero.contains(&0) || value.config != config {
        return Err(failure(exchange, "initialized payload/config identity mismatch"));
    }
    state.config = Some(config);
    state.boot_incarnation = Some(value.boot_incarnation);
    state.supervisor = Some((config.supervisor_id, config.supervisor_generation));
    state.current_binding = Some(config.binding_epoch);
    Ok(())
}

fn validate_register(
    exchange: usize,
    state: &mut ValidationState,
    request: &current::RegisterEffect,
    value: &current::RegisteredPayload,
) -> std::result::Result<(), ConformanceError> {
    let config = require_session(exchange, state)?;
    require_active_service(exchange, state)?;
    require_admission_open(exchange, state)?;
    let binding = state.current_binding.expect("session has binding");
    if request.client_effect == 0
        || request.credit_units == 0
        || value.client_effect != request.client_effect
        || value.native_effect_id == 0
        || value.native_effect_generation == 0
        || value.authority_epoch != config.authority_epoch
        || value.binding_epoch != binding
        || state.effects.contains_key(&request.client_effect)
        || !state.native_effects.insert((value.native_effect_id, value.native_effect_generation))
    {
        return Err(failure(exchange, "registered payload or unique native binding mismatch"));
    }
    state.effects.insert(
        request.client_effect,
        EffectState {
            native_effect_id: value.native_effect_id,
            native_effect_generation: value.native_effect_generation,
            binding_epoch: binding,
            publication_required: request.publication_required,
            prepared: false,
            committed: None,
            terminal: false,
        },
    );
    Ok(())
}

fn validate_commit(
    exchange: usize,
    state: &mut ValidationState,
    request: &current::CommitEffect,
    value: &current::CommittedPayload,
) -> std::result::Result<(), ConformanceError> {
    require_active_effect(exchange, state, request.client_effect, request.binding_epoch)?;
    require_admission_open(exchange, state)?;
    if request.domain_revision == 0 || value.commit_sequence == 0 {
        return Err(failure(exchange, "commit revisions/sequences must be nonzero"));
    }
    let effect = state.effects.get_mut(&request.client_effect).expect("required above");
    if !effect.prepared
        || effect.terminal
        || value.client_effect != request.client_effect
        || value.native_effect_id != effect.native_effect_id
        || value.binding_epoch != request.binding_epoch
        || value.result != request.result
        || value.domain_revision != request.domain_revision
    {
        return Err(failure(exchange, "commit request/receipt/native identity mismatch"));
    }
    match effect.committed {
        None if !value.registry_replay => {
            effect.committed = Some((request.result, request.domain_revision))
        }
        Some(existing)
            if existing == (request.result, request.domain_revision) && value.registry_replay => {}
        _ => return Err(failure(exchange, "commit replay flag or prior commit mismatch")),
    }
    Ok(())
}

fn validate_complete(
    exchange: usize,
    state: &mut ValidationState,
    request: &current::CompleteEffect,
    value: &current::CompletedPayload,
) -> std::result::Result<(), ConformanceError> {
    require_active_effect(exchange, state, request.client_effect, request.binding_epoch)?;
    if value.terminal_sequence == 0 {
        return Err(failure(exchange, "terminal sequence must be nonzero"));
    }
    let effect = state.effects.get_mut(&request.client_effect).expect("required above");
    if effect.terminal
        || effect.committed.map(|commit| commit.0) != Some(request.result)
        || value.client_effect != request.client_effect
        || value.binding_epoch != request.binding_epoch
        || value.publication_pending != effect.publication_required
    {
        return Err(failure(
            exchange,
            "completion commit/result/publication relationship mismatch",
        ));
    }
    effect.terminal = true;
    if value.publication_pending {
        state.pending_publications.insert(request.client_effect);
    }
    Ok(())
}

fn validate_crash(
    exchange: usize,
    state: &mut ValidationState,
    request: &current::CrashService,
    value: &current::ServiceCrashedPayload,
) -> std::result::Result<(), ConformanceError> {
    let config = require_session(exchange, state)?;
    require_active_service(exchange, state)?;
    let active_binding = state.current_binding.expect("session has binding");
    if request.binding_epoch != active_binding
        || state.supervisor != Some((request.supervisor_id, request.supervisor_generation))
        || value.scope_id != config.scope_id
        || value.scope_generation != config.scope_generation
        || value.supervisor_id != request.supervisor_id
        || value.supervisor_generation != request.supervisor_generation
        || value.previous_binding_epoch != active_binding
        || value.crashed_binding_epoch <= active_binding
    {
        return Err(failure(
            exchange,
            "crash active service or strictly-advanced binding mismatch",
        ));
    }
    let mut cohort = BTreeSet::new();
    for member in &value.cohort {
        let Some(effect) = state.effects.get(&member.client_effect) else {
            return Err(failure(exchange, "crash cohort names unknown client effect"));
        };
        let identity = (
            member.client_effect,
            member.native_effect_id,
            member.native_effect_generation,
            member.binding_epoch,
        );
        if effect.terminal
            || effect.native_effect_id != member.native_effect_id
            || effect.native_effect_generation != member.native_effect_generation
            || effect.binding_epoch != active_binding
            || member.binding_epoch != active_binding
            || !cohort.insert(identity)
        {
            return Err(failure(
                exchange,
                "crash old-binding recovery cohort mismatch or duplicate",
            ));
        }
    }
    state.current_binding = Some(value.crashed_binding_epoch);
    state.supervisor = None;
    state.crash = Some(CrashState { crashed_binding_epoch: value.crashed_binding_epoch, cohort });
    Ok(())
}

fn validate_rebind(
    exchange: usize,
    state: &mut ValidationState,
    request: &current::RebindService,
    value: &current::ServiceReboundPayload,
) -> std::result::Result<(), ConformanceError> {
    let config = require_session(exchange, state)?;
    let crash =
        state.crash.as_ref().ok_or_else(|| failure(exchange, "rebind has no prior crash"))?;
    if state.supervisor.is_some()
        || request.crashed_binding_epoch != crash.crashed_binding_epoch
        || value.scope_id != config.scope_id
        || value.scope_generation != config.scope_generation
        || value.supervisor_id != request.replacement_supervisor_id
        || value.supervisor_generation != request.replacement_supervisor_generation
        || value.binding_epoch != crash.crashed_binding_epoch
        || value.recovery_remaining != 0
    {
        return Err(failure(exchange, "rebind scope/service/binding/recovery mismatch"));
    }
    let mut adopted = BTreeSet::new();
    for member in &value.adopted {
        if member.binding_epoch != value.binding_epoch
            || !adopted.insert((
                member.client_effect,
                member.native_effect_id,
                member.native_effect_generation,
                member.previous_binding_epoch,
            ))
        {
            return Err(failure(exchange, "rebind adoption binding mismatch or duplicate"));
        }
    }
    if adopted != crash.cohort {
        return Err(failure(
            exchange,
            "rebind adopted set is not exactly the crash old-binding recovery cohort",
        ));
    }
    for member in &value.adopted {
        let effect = state
            .effects
            .get_mut(&member.client_effect)
            .ok_or_else(|| failure(exchange, "rebind adoption names unknown client effect"))?;
        effect.binding_epoch = value.binding_epoch;
    }
    state.current_binding = Some(value.binding_epoch);
    state.supervisor = Some((value.supervisor_id, value.supervisor_generation));
    state.crash = None;
    Ok(())
}

fn validate_freeze(
    exchange: usize,
    state: &mut ValidationState,
    intent: current::NativePrepareIntent,
    value: &current::FreezePayload,
    ownership: &dyn NeutralOwnershipReceiptVerifier,
) -> std::result::Result<(), ConformanceError> {
    let config = require_session(exchange, state)?;
    require_active_service(exchange, state)?;
    if let Some(existing) = state.freeze {
        if existing.intent != intent {
            return Err(failure(exchange, "successful freeze conflicts with existing handoff"));
        }
        if existing.payload != *value {
            return Err(failure(
                exchange,
                "repeated freeze did not preserve immutable frozen context",
            ));
        }
        verify_prepare_ownership(exchange, intent, ownership)?;
        return Ok(());
    }
    let nonzero = [
        intent.handoff_id,
        intent.log_identity,
        intent.intent_position,
        intent.service_incarnation,
        intent.key_identity,
        intent.request_digest,
        value.registry_instance,
        value.boot_incarnation,
        value.freeze_generation,
        value.cohort_digest,
        value.classification_digest,
    ];
    let live_effects = state.effects.values().filter(|effect| !effect.terminal).count();
    let committed = state
        .effects
        .values()
        .filter(|effect| !effect.terminal && effect.committed.is_some())
        .count();
    if nonzero.contains(&0)
        || value.handoff_id != intent.handoff_id
        || value.boot_incarnation != state.boot_incarnation.expect("session has boot")
        || value.scope_id != config.scope_id
        || value.scope_generation != config.scope_generation
        || value.authority_epoch != config.authority_epoch
        || value.binding_epoch != state.current_binding.expect("session has binding")
        || value.frozen_scope_revision == 0
        || value.cohort_size != live_effects
        || value.committed_at_freeze != committed
    {
        return Err(failure(exchange, "freeze identity/context/cohort relationship mismatch"));
    }
    verify_prepare_ownership(exchange, intent, ownership)?;
    state.freeze = Some(FreezeState {
        intent,
        payload: *value,
        freeze_generation: value.freeze_generation,
        frozen_scope_revision: value.frozen_scope_revision,
        admission_frozen: true,
    });
    observe_scope_revision(exchange, state, value.frozen_scope_revision)?;
    Ok(())
}

fn verify_prepare_ownership(
    exchange: usize,
    intent: current::NativePrepareIntent,
    ownership: &dyn NeutralOwnershipReceiptVerifier,
) -> std::result::Result<(), ConformanceError> {
    ownership
        .verify_neutral_ownership_receipt(NeutralOwnershipReceiptBinding {
            branch: NeutralOwnershipBranch::Prepare,
            handoff_id: intent.handoff_id,
            freeze_generation: None,
            log_identity: intent.log_identity,
            position: intent.intent_position,
            service_incarnation: intent.service_incarnation,
            key_identity: intent.key_identity,
            request_digest: intent.request_digest,
        })
        .map_err(|error| failure(exchange, format!("external neutral prepare receipt: {error}")))
}

fn validate_abort_uncommitted(
    exchange: usize,
    state: &mut ValidationState,
    value: &current::AbortProgressPayload,
) -> std::result::Result<(), ConformanceError> {
    let freeze =
        state.freeze.ok_or_else(|| failure(exchange, "abort-uncommitted has no freeze"))?;
    if !freeze.admission_frozen {
        return Err(failure(exchange, "abort-uncommitted after admission thaw"));
    }
    let mut publications = BTreeSet::new();
    for client in &value.publication_effects {
        if !state.effects.contains_key(client) || !publications.insert(*client) {
            return Err(failure(exchange, "abort publication set is unknown or duplicated"));
        }
    }
    if value.aborted > state.effects.values().filter(|effect| !effect.terminal).count()
        || (!publications.is_empty()
            && value.readiness != current::NativeReadiness::PublicationPending)
    {
        return Err(failure(exchange, "abort count/readiness relationship mismatch"));
    }
    state.pending_publications.extend(publications);
    Ok(())
}

fn validate_thaw(
    exchange: usize,
    state: &mut ValidationState,
    decision: current::NativeOwnershipDecision,
    value: &current::ThawPayload,
    ownership: &dyn NeutralOwnershipReceiptVerifier,
) -> std::result::Result<(), ConformanceError> {
    validate_decision(exchange, state, decision, NeutralOwnershipBranch::Abort, ownership)?;
    let freeze = state.freeze.as_mut().expect("validated above");
    if value.handoff_id != decision.handoff_id
        || value.freeze_generation != decision.freeze_generation
        || value.decision_position != decision.decision_position
    {
        return Err(failure(exchange, "thaw payload does not echo verified abort decision"));
    }
    freeze.admission_frozen = false;
    state.closed = false;
    Ok(())
}

fn validate_decision(
    exchange: usize,
    state: &ValidationState,
    decision: current::NativeOwnershipDecision,
    branch: NeutralOwnershipBranch,
    ownership: &dyn NeutralOwnershipReceiptVerifier,
) -> std::result::Result<(), ConformanceError> {
    let freeze =
        state.freeze.ok_or_else(|| failure(exchange, "ownership decision has no freeze"))?;
    let intent = freeze.intent;
    if !freeze.admission_frozen
        || decision.handoff_id != intent.handoff_id
        || decision.freeze_generation != freeze.freeze_generation
        || decision.log_identity != intent.log_identity
        || decision.decision_position <= intent.intent_position
        || decision.service_incarnation != intent.service_incarnation
        || decision.key_identity != intent.key_identity
        || decision.request_digest != intent.request_digest
    {
        return Err(failure(
            exchange,
            "ownership decision does not bind the frozen native identity",
        ));
    }
    ownership
        .verify_neutral_ownership_receipt(NeutralOwnershipReceiptBinding {
            branch,
            handoff_id: decision.handoff_id,
            freeze_generation: Some(decision.freeze_generation),
            log_identity: decision.log_identity,
            position: decision.decision_position,
            service_incarnation: decision.service_incarnation,
            key_identity: decision.key_identity,
            request_digest: decision.request_digest,
        })
        .map_err(|error| failure(exchange, format!("external neutral decision receipt: {error}")))
}

fn validate_progress(
    exchange: usize,
    state: &mut ValidationState,
    value: &current::HandoffProgressPayload,
    may_transition: bool,
) -> std::result::Result<(), ConformanceError> {
    let config = require_session(exchange, state)?;
    let freeze = state.freeze.ok_or_else(|| failure(exchange, "handoff progress has no freeze"))?;
    if value.freeze_generation != freeze.freeze_generation
        || value.authority_epoch != config.authority_epoch
        || value.binding_epoch != state.current_binding.expect("session has binding")
        || value.scope_revision < freeze.frozen_scope_revision
    {
        return Err(failure(
            exchange,
            "handoff progress freeze/authority/binding/revision mismatch",
        ));
    }

    match value.status {
        current::NativeHandoffStatus::Frozen => {
            if value.readiness.is_none()
                || value.native_effect.is_some()
                || value.publication_pending
                || value.terminal_manifest_digest.is_some()
            {
                return Err(failure(exchange, "Frozen progress option shape mismatch"));
            }
        }
        current::NativeHandoffStatus::Aborted => {
            require_empty_progress_options(exchange, value)?;
        }
        current::NativeHandoffStatus::Closing => {
            if value.readiness.is_some() || value.terminal_manifest_digest.is_some() {
                return Err(failure(exchange, "Closing progress option shape mismatch"));
            }
            if value.publication_pending && value.native_effect.is_none() {
                return Err(failure(exchange, "Closing publication lacks native effect"));
            }
            if !may_transition && (value.native_effect.is_some() || value.publication_pending) {
                return Err(failure(
                    exchange,
                    "query cannot stage a close-step terminal/publication",
                ));
            }
            if may_transition && let Some(client) = value.native_effect {
                let effect = state.effects.get_mut(&client).ok_or_else(|| {
                    failure(exchange, "Closing progress names unknown native effect")
                })?;
                if effect.terminal || effect.publication_required != value.publication_pending {
                    return Err(failure(
                        exchange,
                        "Closing terminal/publication relationship mismatch",
                    ));
                }
                effect.terminal = true;
                if value.publication_pending {
                    state.pending_publications.insert(client);
                }
            }
        }
        current::NativeHandoffStatus::Retained => {
            require_empty_progress_options(exchange, value)?;
        }
        current::NativeHandoffStatus::Closed => {
            if value.readiness.is_some()
                || value.native_effect.is_some()
                || value.publication_pending
                || value.pending_publications != 0
                || value.live_effects != 0
                || value.terminal_manifest_digest.is_none_or(|digest| digest == 0)
                || !state.pending_publications.is_empty()
            {
                return Err(failure(
                    exchange,
                    "Closed observed before publication ACK or without exact terminal shape",
                ));
            }
            state.closed = true;
        }
    }
    if value.pending_publications != state.pending_publications.len() {
        return Err(failure(exchange, "reported pending-publication count mismatch"));
    }
    let known_live = state.effects.values().filter(|effect| !effect.terminal).count();
    if value.live_effects > known_live {
        return Err(failure(exchange, "reported live effects exceed known nonterminal effects"));
    }
    observe_scope_revision(exchange, state, value.scope_revision)
}

fn require_empty_progress_options(
    exchange: usize,
    value: &current::HandoffProgressPayload,
) -> std::result::Result<(), ConformanceError> {
    if value.readiness.is_some()
        || value.native_effect.is_some()
        || value.publication_pending
        || value.terminal_manifest_digest.is_some()
    {
        return Err(failure(exchange, "handoff status option shape mismatch"));
    }
    Ok(())
}

fn observe_scope_revision(
    exchange: usize,
    state: &mut ValidationState,
    revision: u64,
) -> std::result::Result<(), ConformanceError> {
    if revision == 0 || state.last_scope_revision.is_some_and(|previous| revision < previous) {
        return Err(failure(exchange, "scope revision is zero or regressed"));
    }
    state.last_scope_revision = Some(revision);
    Ok(())
}

fn require_session(
    exchange: usize,
    state: &ValidationState,
) -> std::result::Result<current::PeerConfig, ConformanceError> {
    state.config.ok_or_else(|| failure(exchange, "successful command before initialize"))
}

fn require_active_service(
    exchange: usize,
    state: &ValidationState,
) -> std::result::Result<(), ConformanceError> {
    if state.supervisor.is_none() || state.crash.is_some() {
        return Err(failure(exchange, "successful command while service binding is crashed"));
    }
    Ok(())
}

fn require_admission_open(
    exchange: usize,
    state: &ValidationState,
) -> std::result::Result<(), ConformanceError> {
    if state.freeze.is_some_and(|freeze| freeze.admission_frozen) {
        return Err(failure(exchange, "successful admission transition while frozen"));
    }
    Ok(())
}

fn require_active_effect(
    exchange: usize,
    state: &ValidationState,
    client_effect: u64,
    binding_epoch: u64,
) -> std::result::Result<(), ConformanceError> {
    require_session(exchange, state)?;
    require_active_service(exchange, state)?;
    let current_binding = state.current_binding.expect("session has binding");
    let effect = state
        .effects
        .get(&client_effect)
        .ok_or_else(|| failure(exchange, "successful command names unknown client effect"))?;
    if binding_epoch == 0
        || binding_epoch != current_binding
        || effect.binding_epoch != current_binding
    {
        return Err(failure(
            exchange,
            "successful effect command does not use adopted current binding",
        ));
    }
    Ok(())
}

fn cache_exchange(
    cache: &mut BTreeMap<u64, CachedExchange>,
    request_id: u64,
    request: Vec<u8>,
    response: Vec<u8>,
) {
    cache.insert(request_id, CachedExchange { request, response });
}

fn failure(exchange: usize, detail: impl Into<String>) -> ConformanceError {
    ConformanceError::new(format!(
        "current Nexus effect-peer v1 exchange {exchange}: {}",
        detail.into()
    ))
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::VecDeque};

    use super::*;

    struct AllowOwnership;

    impl NeutralOwnershipReceiptVerifier for AllowOwnership {
        fn verify_neutral_ownership_receipt(
            &self,
            _binding: NeutralOwnershipReceiptBinding,
        ) -> std::result::Result<(), String> {
            Ok(())
        }
    }

    struct ExpectOwnership {
        branches: RefCell<VecDeque<NeutralOwnershipBranch>>,
    }

    impl ExpectOwnership {
        fn new(branches: impl IntoIterator<Item = NeutralOwnershipBranch>) -> Self {
            Self { branches: RefCell::new(branches.into_iter().collect()) }
        }
    }

    impl NeutralOwnershipReceiptVerifier for ExpectOwnership {
        fn verify_neutral_ownership_receipt(
            &self,
            binding: NeutralOwnershipReceiptBinding,
        ) -> std::result::Result<(), String> {
            let expected = self
                .branches
                .borrow_mut()
                .pop_front()
                .ok_or_else(|| "unexpected ownership verifier call".to_owned())?;
            if expected != binding.branch {
                return Err(format!("expected {expected:?}, observed {:?}", binding.branch));
            }
            Ok(())
        }
    }

    struct RejectOwnership(NeutralOwnershipBranch);

    impl NeutralOwnershipReceiptVerifier for RejectOwnership {
        fn verify_neutral_ownership_receipt(
            &self,
            binding: NeutralOwnershipReceiptBinding,
        ) -> std::result::Result<(), String> {
            if binding.branch == self.0 { Err("receipt unavailable".to_owned()) } else { Ok(()) }
        }
    }

    #[derive(Default)]
    struct ReceiptChain {
        sequence: u64,
        previous: Option<String>,
    }

    impl ReceiptChain {
        fn success(
            &mut self,
            request: current::PeerRequest,
            payload: current::NativeReceiptPayload,
        ) -> CurrentEffectPeerV1RawExchange {
            let request_bytes = current::canonical_request_bytes(&request).unwrap();
            self.sequence += 1;
            let receipt = current::NativeReceipt::new(
                self.sequence,
                current::sha256_hex(&request_bytes),
                self.previous.clone(),
                payload,
            )
            .unwrap();
            self.previous = Some(receipt.receipt_sha256.clone());
            exchange(request_bytes, current::PeerResponse::success(request.request_id, receipt))
        }

        fn error(
            &self,
            request: current::PeerRequest,
            code: &str,
        ) -> CurrentEffectPeerV1RawExchange {
            let request_id = request.request_id;
            exchange(
                current::canonical_request_bytes(&request).unwrap(),
                current::PeerResponse::error(request_id, code, "fixture error"),
            )
        }

        fn from_transcript(transcript: &[CurrentEffectPeerV1RawExchange]) -> Self {
            let receipt = transcript
                .iter()
                .rev()
                .find_map(|item| {
                    serde_json::from_slice::<current::PeerResponse>(&item.response).ok()?.receipt
                })
                .expect("transcript has successful receipt");
            Self { sequence: receipt.sequence, previous: Some(receipt.receipt_sha256) }
        }
    }

    #[test]
    fn canonical_commit_branch_covers_current_wire_and_ack_before_closure() {
        let transcript = commit_transcript();
        let verifier =
            ExpectOwnership::new([NeutralOwnershipBranch::Prepare, NeutralOwnershipBranch::Commit]);
        let report =
            validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();
        assert_eq!(report.status, "candidate-unqualified-local-transcript-validation");
        assert_eq!(report.exchanges, 14);
        assert_eq!(report.successful_receipts, 13);
        assert_eq!(report.native_errors, 1);
        assert_eq!(report.exact_replays, 0);
        assert!(report.last_receipt_sha256.is_some());
        assert_eq!(
            report.dispositions[11],
            CurrentEffectPeerV1Disposition::CandidateClosureRequiresNeutralManifest
        );
    }

    #[test]
    fn source_derived_codec_serializes_all_fourteen_operations_and_receipts() {
        let mut transcript = commit_transcript();
        transcript.extend(abort_transcript(false));
        let operations = transcript
            .iter()
            .map(|item| serde_json::from_slice::<serde_json::Value>(&item.request).unwrap())
            .map(|value| value["command"]["operation"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>();
        let receipt_kinds = transcript
            .iter()
            .filter_map(|item| {
                serde_json::from_slice::<serde_json::Value>(&item.response).unwrap()["receipt"]
                    ["kind"]
                    .as_str()
                    .map(str::to_owned)
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            operations,
            expected_names(&[
                "initialize",
                "register",
                "prepare",
                "commit",
                "complete",
                "acknowledge-publication",
                "crash-service",
                "rebind-service",
                "freeze",
                "abort-uncommitted",
                "thaw",
                "close-step",
                "query",
                "shutdown",
            ])
        );
        assert_eq!(
            receipt_kinds,
            expected_names(&[
                "initialized",
                "effect-registered",
                "effect-prepared",
                "effect-committed",
                "effect-completed",
                "publication-acknowledged",
                "service-crashed",
                "service-rebound",
                "admission-frozen",
                "uncommitted-aborted",
                "admission-thawed",
                "closure-progress",
                "handoff-query",
                "shutdown",
            ])
        );
    }

    #[test]
    fn canonical_abort_branch_covers_thaw_and_source_recovery_is_not_neutral_thaw() {
        let transcript = abort_transcript(false);
        let verifier =
            ExpectOwnership::new([NeutralOwnershipBranch::Prepare, NeutralOwnershipBranch::Abort]);
        let report =
            validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();
        assert_eq!(
            report.dispositions.last(),
            Some(&CurrentEffectPeerV1Disposition::CandidateThaw)
        );

        let recovery = abort_transcript(true);
        let verifier =
            ExpectOwnership::new([NeutralOwnershipBranch::Prepare, NeutralOwnershipBranch::Abort]);
        let report =
            validate_current_nexus_effect_peer_v1_transcript(&recovery, &verifier).unwrap();
        assert_eq!(
            report.dispositions.last(),
            Some(&CurrentEffectPeerV1Disposition::ThawRequiresSourceRecovery)
        );
    }

    #[test]
    fn codec_unknown_fields_pairing_and_chain_mutations_fail_closed() {
        let canonical = commit_transcript();

        let mut unknown_request = canonical[..1].to_vec();
        let mut request: serde_json::Value =
            serde_json::from_slice(&unknown_request[0].request).unwrap();
        request["extension"] = serde_json::Value::Bool(true);
        unknown_request[0].request = serde_json::to_vec(&request).unwrap();
        assert_invalid(&unknown_request);

        let mut unknown_response = canonical[..1].to_vec();
        let mut response: serde_json::Value =
            serde_json::from_slice(&unknown_response[0].response).unwrap();
        response["extension"] = serde_json::Value::Bool(true);
        unknown_response[0].response = serde_json::to_vec(&response).unwrap();
        assert_invalid(&unknown_response);

        let mut nested_request = canonical[..2].to_vec();
        let mut request: serde_json::Value =
            serde_json::from_slice(&nested_request[1].request).unwrap();
        request["command"]["body"]["extension"] = serde_json::Value::Bool(true);
        nested_request[1].request = serde_json::to_vec(&request).unwrap();
        assert_invalid(&nested_request);

        let mut receipt_field = canonical[..2].to_vec();
        let mut response: serde_json::Value =
            serde_json::from_slice(&receipt_field[1].response).unwrap();
        response["receipt"]["extension"] = serde_json::Value::Bool(true);
        receipt_field[1].response = serde_json::to_vec(&response).unwrap();
        assert_invalid(&receipt_field);

        let mut payload_field = canonical[..2].to_vec();
        let mut response: serde_json::Value =
            serde_json::from_slice(&payload_field[1].response).unwrap();
        response["receipt"]["payload"]["value"]["extension"] = serde_json::Value::Bool(true);
        payload_field[1].response = serde_json::to_vec(&response).unwrap();
        assert_invalid(&payload_field);

        let mut wrong_pair = canonical[..2].to_vec();
        resign_payload(&mut wrong_pair[1], current::NativeReceiptPayload::Shutdown);
        assert_invalid(&wrong_pair);

        let mut wrong_sequence = canonical[..2].to_vec();
        mutate_receipt(&mut wrong_sequence[1], |receipt| receipt.sequence += 1);
        assert_invalid(&wrong_sequence);

        let mut wrong_parent = canonical[..2].to_vec();
        mutate_receipt(&mut wrong_parent[1], |receipt| {
            receipt.previous_receipt_sha256 = Some("00".repeat(32));
        });
        assert_invalid(&wrong_parent);

        let mut wrong_digest = canonical[..2].to_vec();
        mutate_receipt(&mut wrong_digest[1], |receipt| {
            receipt.receipt_sha256 = "00".repeat(32);
        });
        assert_invalid(&wrong_digest);
    }

    #[test]
    fn stale_selector_is_rejected_and_stale_error_cannot_mask_current_binding() {
        let canonical = commit_transcript();
        let mut stale_success = canonical[..7].to_vec();
        let stale_request: current::PeerRequest =
            serde_json::from_slice(&stale_success[5].request).unwrap();
        let chain = ReceiptChain::from_transcript(&stale_success[..5]);
        let receipt = current::NativeReceipt::new(
            chain.sequence + 1,
            current::request_sha256(&stale_request).unwrap(),
            chain.previous,
            current::NativeReceiptPayload::EffectCommitted(current::CommittedPayload {
                client_effect: 60,
                native_effect_id: 100,
                binding_epoch: 1,
                commit_sequence: 9,
                result: 8,
                domain_revision: 1,
                registry_replay: false,
            }),
        )
        .unwrap();
        stale_success[5].response =
            serde_json::to_vec(&current::PeerResponse::success(6, receipt)).unwrap();
        stale_success.truncate(6);
        assert_invalid(&stale_success);

        let mut current_as_stale = canonical[..5].to_vec();
        let chain = ReceiptChain::from_transcript(&current_as_stale);
        current_as_stale.push(chain.error(
            request(
                90,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect: 60,
                    binding_epoch: 2,
                    result: 8,
                    domain_revision: 1,
                }),
            ),
            "stale-binding",
        ));
        assert_invalid(&current_as_stale);
    }

    #[test]
    fn crash_and_rebind_relationship_mutations_fail_after_resigning() {
        let canonical = commit_transcript();

        let mut no_advance = canonical[..4].to_vec();
        mutate_payload(&mut no_advance[3], |payload| {
            let current::NativeReceiptPayload::ServiceCrashed(value) = payload else {
                panic!("crash payload")
            };
            value.crashed_binding_epoch = 1;
        });
        assert_invalid(&no_advance);

        let mut duplicate = canonical[..4].to_vec();
        mutate_payload(&mut duplicate[3], |payload| {
            let current::NativeReceiptPayload::ServiceCrashed(value) = payload else {
                panic!("crash payload")
            };
            value.cohort.push(value.cohort[0]);
        });
        assert_invalid(&duplicate);

        let mut wrong_adoption = canonical[..5].to_vec();
        mutate_payload(&mut wrong_adoption[4], |payload| {
            let current::NativeReceiptPayload::ServiceRebound(value) = payload else {
                panic!("rebind payload")
            };
            value.adopted[0].native_effect_generation += 1;
        });
        assert_invalid(&wrong_adoption);

        let mut wrong_binding = canonical[..5].to_vec();
        mutate_payload(&mut wrong_binding[4], |payload| {
            let current::NativeReceiptPayload::ServiceRebound(value) = payload else {
                panic!("rebind payload")
            };
            value.adopted[0].binding_epoch = 3;
        });
        assert_invalid(&wrong_binding);

        let mut incomplete = canonical[..5].to_vec();
        mutate_payload(&mut incomplete[4], |payload| {
            let current::NativeReceiptPayload::ServiceRebound(value) = payload else {
                panic!("rebind payload")
            };
            value.recovery_remaining = 1;
        });
        assert_invalid(&incomplete);
    }

    #[test]
    fn completion_publication_and_ack_before_closed_are_enforced() {
        let canonical = commit_transcript();
        let mut wrong_pending = canonical[..8].to_vec();
        mutate_payload(&mut wrong_pending[7], |payload| {
            let current::NativeReceiptPayload::EffectCompleted(value) = payload else {
                panic!("completion payload")
            };
            value.publication_pending = false;
        });
        assert_invalid(&wrong_pending);

        let mut no_ack = canonical[..8].to_vec();
        let mut chain = ReceiptChain::from_transcript(&no_ack);
        let intent = prepare_intent();
        no_ack.push(chain.success(
            request(50, current::PeerCommand::Freeze(intent)),
            current::NativeReceiptPayload::AdmissionFrozen(freeze_payload(10, 2)),
        ));
        no_ack.push(chain.success(
            request(51, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closed_progress(11, 1, 2)),
        ));
        assert_invalid(&no_ack);
    }

    #[test]
    fn close_step_staged_publication_requires_later_ack_before_closed() {
        let mut chain = ReceiptChain::default();
        let config = config();
        let selector = current::EffectSelector { client_effect: 50, binding_epoch: 1 };
        let mut transcript = vec![chain.success(
            request(1, current::PeerCommand::Initialize(config)),
            current::NativeReceiptPayload::Initialized(current::InitializedPayload {
                process_id: 1000,
                boot_incarnation: 1,
                config,
            }),
        )];
        transcript.push(chain.success(
            request(
                2,
                current::PeerCommand::Register(current::RegisterEffect {
                    client_effect: 50,
                    operation_class: 51,
                    syscall_number: 52,
                    syscall_arguments: [0; 6],
                    credit_units: 1,
                    publication_required: true,
                }),
            ),
            current::NativeReceiptPayload::EffectRegistered(current::RegisteredPayload {
                client_effect: 50,
                native_effect_id: 101,
                native_effect_generation: 1,
                authority_epoch: 7,
                binding_epoch: 1,
            }),
        ));
        transcript.push(chain.success(
            request(3, current::PeerCommand::Prepare(selector)),
            current::NativeReceiptPayload::EffectPrepared(selector),
        ));
        transcript.push(chain.success(
            request(
                4,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect: 50,
                    binding_epoch: 1,
                    result: 9,
                    domain_revision: 1,
                }),
            ),
            current::NativeReceiptPayload::EffectCommitted(current::CommittedPayload {
                client_effect: 50,
                native_effect_id: 101,
                binding_epoch: 1,
                commit_sequence: 9,
                result: 9,
                domain_revision: 1,
                registry_replay: false,
            }),
        ));
        let mut frozen = freeze_payload(10, 1);
        frozen.cohort_size = 1;
        frozen.committed_at_freeze = 1;
        transcript.push(chain.success(
            request(5, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(frozen),
        ));
        transcript.push(chain.success(
            request(6, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(current::HandoffProgressPayload {
                status: current::NativeHandoffStatus::Closing,
                readiness: None,
                freeze_generation: 10,
                scope_revision: 11,
                authority_epoch: 7,
                binding_epoch: 1,
                live_effects: 0,
                pending_publications: 1,
                native_effect: Some(50),
                publication_pending: true,
                terminal_manifest_digest: None,
            }),
        ));
        let before_ack = transcript.clone();
        let mut wrong_close_publication = before_ack.clone();
        mutate_payload(wrong_close_publication.last_mut().expect("closing exchange"), |payload| {
            let current::NativeReceiptPayload::ClosureProgress(value) = payload else {
                panic!("close progress")
            };
            value.publication_pending = false;
            value.pending_publications = 0;
        });
        assert_invalid(&wrong_close_publication);

        transcript.push(chain.success(
            request(7, current::PeerCommand::AcknowledgePublication(selector)),
            current::NativeReceiptPayload::PublicationAcknowledged(selector),
        ));
        transcript.push(chain.success(
            request(8, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closed_progress(12, 0, 1)),
        ));
        let verifier = ExpectOwnership::new([
            NeutralOwnershipBranch::Prepare,
            NeutralOwnershipBranch::Commit,
            NeutralOwnershipBranch::Commit,
        ]);
        validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();

        let mut without_ack = before_ack;
        let mut chain = ReceiptChain::from_transcript(&without_ack);
        without_ack.push(chain.success(
            request(8, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closed_progress(12, 1, 1)),
        ));
        let verifier = ExpectOwnership::new([
            NeutralOwnershipBranch::Prepare,
            NeutralOwnershipBranch::Commit,
            NeutralOwnershipBranch::Commit,
        ]);
        assert!(validate_current_nexus_effect_peer_v1_transcript(&without_ack, &verifier).is_err());
    }

    #[test]
    fn neutral_ownership_receipt_verifier_is_mandatory_and_branch_exact() {
        let canonical = commit_transcript();
        assert!(
            validate_current_nexus_effect_peer_v1_transcript(
                &canonical[..10],
                &RejectOwnership(NeutralOwnershipBranch::Prepare),
            )
            .is_err()
        );

        let verifier =
            ExpectOwnership::new([NeutralOwnershipBranch::Prepare, NeutralOwnershipBranch::Abort]);
        assert!(
            validate_current_nexus_effect_peer_v1_transcript(&canonical[..12], &verifier).is_err()
        );
    }

    #[test]
    fn replay_is_byte_exact_and_request_id_conflict_is_failure_atomic() {
        let canonical = commit_transcript();
        let replayed = vec![canonical[0].clone(), canonical[0].clone(), canonical[1].clone()];
        let report =
            validate_current_nexus_effect_peer_v1_transcript(&replayed, &AllowOwnership).unwrap();
        assert_eq!(report.exact_replays, 1);
        assert_eq!(report.successful_receipts, 2);

        let first = canonical[0].clone();
        let conflict_request = request(1, current::PeerCommand::Shutdown);
        let conflict = exchange(
            current::canonical_request_bytes(&conflict_request).unwrap(),
            current::PeerResponse::error(1, "request-id-conflict", "different canonical bytes"),
        );
        let transcript = vec![first.clone(), conflict, canonical[1].clone()];
        let report =
            validate_current_nexus_effect_peer_v1_transcript(&transcript, &AllowOwnership).unwrap();
        assert_eq!(report.native_errors, 1);
        assert_eq!(report.successful_receipts, 2);

        let bad_conflict = exchange(
            current::canonical_request_bytes(&conflict_request).unwrap(),
            current::PeerResponse::error(1, "invalid-request", "wrong conflict response"),
        );
        assert!(
            validate_current_nexus_effect_peer_v1_transcript(
                &[first, bad_conflict],
                &AllowOwnership,
            )
            .is_err()
        );
    }

    fn commit_transcript() -> Vec<CurrentEffectPeerV1RawExchange> {
        let mut chain = ReceiptChain::default();
        let config = config();
        let selector = current::EffectSelector { client_effect: 60, binding_epoch: 1 };
        let mut transcript = vec![chain.success(
            request(1, current::PeerCommand::Initialize(config)),
            current::NativeReceiptPayload::Initialized(current::InitializedPayload {
                process_id: 1000,
                boot_incarnation: 1,
                config,
            }),
        )];
        transcript.push(chain.success(
            request(
                2,
                current::PeerCommand::Register(current::RegisterEffect {
                    client_effect: 60,
                    operation_class: 61,
                    syscall_number: 62,
                    syscall_arguments: [0; 6],
                    credit_units: 1,
                    publication_required: true,
                }),
            ),
            current::NativeReceiptPayload::EffectRegistered(current::RegisteredPayload {
                client_effect: 60,
                native_effect_id: 100,
                native_effect_generation: 1,
                authority_epoch: 7,
                binding_epoch: 1,
            }),
        ));
        transcript.push(chain.success(
            request(3, current::PeerCommand::Prepare(selector)),
            current::NativeReceiptPayload::EffectPrepared(selector),
        ));
        transcript.push(chain.success(
            request(
                4,
                current::PeerCommand::CrashService(current::CrashService {
                    supervisor_id: 11,
                    supervisor_generation: 1,
                    binding_epoch: 1,
                }),
            ),
            current::NativeReceiptPayload::ServiceCrashed(current::ServiceCrashedPayload {
                scope_id: 10,
                scope_generation: 1,
                supervisor_id: 11,
                supervisor_generation: 1,
                previous_binding_epoch: 1,
                crashed_binding_epoch: 2,
                cohort: vec![current::CrashedEffectPayload {
                    client_effect: 60,
                    native_effect_id: 100,
                    native_effect_generation: 1,
                    binding_epoch: 1,
                }],
            }),
        ));
        transcript.push(chain.success(
            request(
                5,
                current::PeerCommand::RebindService(current::RebindService {
                    crashed_binding_epoch: 2,
                    replacement_supervisor_id: 13,
                    replacement_supervisor_generation: 2,
                }),
            ),
            current::NativeReceiptPayload::ServiceRebound(current::ServiceReboundPayload {
                scope_id: 10,
                scope_generation: 1,
                supervisor_id: 13,
                supervisor_generation: 2,
                binding_epoch: 2,
                adopted: vec![current::AdoptedEffectPayload {
                    client_effect: 60,
                    native_effect_id: 100,
                    native_effect_generation: 1,
                    previous_binding_epoch: 1,
                    binding_epoch: 2,
                }],
                recovery_remaining: 0,
            }),
        ));
        transcript.push(chain.error(
            request(
                6,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect: 60,
                    binding_epoch: 1,
                    result: 8,
                    domain_revision: 1,
                }),
            ),
            "stale-binding",
        ));
        transcript.push(chain.success(
            request(
                7,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect: 60,
                    binding_epoch: 2,
                    result: 8,
                    domain_revision: 1,
                }),
            ),
            current::NativeReceiptPayload::EffectCommitted(current::CommittedPayload {
                client_effect: 60,
                native_effect_id: 100,
                binding_epoch: 2,
                commit_sequence: 9,
                result: 8,
                domain_revision: 1,
                registry_replay: false,
            }),
        ));
        transcript.push(chain.success(
            request(
                8,
                current::PeerCommand::Complete(current::CompleteEffect {
                    client_effect: 60,
                    binding_epoch: 2,
                    result: 8,
                }),
            ),
            current::NativeReceiptPayload::EffectCompleted(current::CompletedPayload {
                client_effect: 60,
                binding_epoch: 2,
                terminal_sequence: 10,
                publication_pending: true,
            }),
        ));
        transcript.push(chain.success(
            request(
                9,
                current::PeerCommand::AcknowledgePublication(current::EffectSelector {
                    client_effect: 60,
                    binding_epoch: 2,
                }),
            ),
            current::NativeReceiptPayload::PublicationAcknowledged(current::EffectSelector {
                client_effect: 60,
                binding_epoch: 2,
            }),
        ));
        transcript.push(chain.success(
            request(10, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(freeze_payload(10, 2)),
        ));
        transcript.push(chain.success(
            request(11, current::PeerCommand::AbortUncommitted),
            current::NativeReceiptPayload::UncommittedAborted(current::AbortProgressPayload {
                aborted: 0,
                publication_effects: vec![],
                readiness: current::NativeReadiness::ReadyToCommit,
            }),
        ));
        transcript.push(chain.success(
            request(12, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closed_progress(11, 0, 2)),
        ));
        transcript.push(chain.success(
            request(13, current::PeerCommand::Query),
            current::NativeReceiptPayload::HandoffQuery(closed_progress(11, 0, 2)),
        ));
        transcript.push(chain.success(
            request(14, current::PeerCommand::Shutdown),
            current::NativeReceiptPayload::Shutdown,
        ));
        transcript
    }

    fn abort_transcript(source_recovery_required: bool) -> Vec<CurrentEffectPeerV1RawExchange> {
        let mut chain = ReceiptChain::default();
        let config = config();
        vec![
            chain.success(
                request(1, current::PeerCommand::Initialize(config)),
                current::NativeReceiptPayload::Initialized(current::InitializedPayload {
                    process_id: 1000,
                    boot_incarnation: 1,
                    config,
                }),
            ),
            chain.success(
                request(2, current::PeerCommand::Freeze(prepare_intent())),
                current::NativeReceiptPayload::AdmissionFrozen(freeze_payload(10, 1)),
            ),
            chain.success(
                request(3, current::PeerCommand::Thaw(decision(10))),
                current::NativeReceiptPayload::AdmissionThawed(current::ThawPayload {
                    handoff_id: 20,
                    freeze_generation: 10,
                    decision_position: 26,
                    source_recovery_required,
                }),
            ),
        ]
    }

    fn config() -> current::PeerConfig {
        current::PeerConfig {
            scope_id: 10,
            scope_generation: 1,
            authority_epoch: 7,
            binding_epoch: 1,
            supervisor_id: 11,
            supervisor_generation: 1,
            task_id: 12,
            task_generation: 1,
            credit_class: 1,
            credit_limit: 4,
        }
    }

    fn prepare_intent() -> current::NativePrepareIntent {
        current::NativePrepareIntent {
            handoff_id: 20,
            log_identity: 21,
            intent_position: 22,
            service_incarnation: 23,
            key_identity: 24,
            request_digest: 25,
        }
    }

    fn decision(freeze_generation: u64) -> current::NativeOwnershipDecision {
        current::NativeOwnershipDecision {
            handoff_id: 20,
            freeze_generation,
            log_identity: 21,
            decision_position: 26,
            service_incarnation: 23,
            key_identity: 24,
            request_digest: 25,
        }
    }

    fn freeze_payload(freeze_generation: u64, binding_epoch: u64) -> current::FreezePayload {
        current::FreezePayload {
            handoff_id: 20,
            registry_instance: 30,
            boot_incarnation: 1,
            scope_id: 10,
            scope_generation: 1,
            authority_epoch: 7,
            binding_epoch,
            frozen_scope_revision: 10,
            freeze_generation,
            cohort_digest: 31,
            classification_digest: 32,
            cohort_size: 0,
            committed_at_freeze: 0,
            readiness: current::NativeReadiness::ReadyToCommit,
        }
    }

    fn closed_progress(
        scope_revision: u64,
        pending_publications: usize,
        binding_epoch: u64,
    ) -> current::HandoffProgressPayload {
        current::HandoffProgressPayload {
            status: current::NativeHandoffStatus::Closed,
            readiness: None,
            freeze_generation: 10,
            scope_revision,
            authority_epoch: 7,
            binding_epoch,
            live_effects: 0,
            pending_publications,
            native_effect: None,
            publication_pending: false,
            terminal_manifest_digest: Some(99),
        }
    }

    fn request(request_id: u64, command: current::PeerCommand) -> current::PeerRequest {
        current::PeerRequest { schema: current::REQUEST_SCHEMA.to_owned(), request_id, command }
    }

    fn exchange(
        request: Vec<u8>,
        response: current::PeerResponse,
    ) -> CurrentEffectPeerV1RawExchange {
        CurrentEffectPeerV1RawExchange { request, response: serde_json::to_vec(&response).unwrap() }
    }

    fn assert_invalid(transcript: &[CurrentEffectPeerV1RawExchange]) {
        assert!(
            validate_current_nexus_effect_peer_v1_transcript(transcript, &AllowOwnership).is_err(),
            "mutated transcript unexpectedly validated",
        );
    }

    fn expected_names(values: &[&str]) -> BTreeSet<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn mutate_receipt(
        exchange: &mut CurrentEffectPeerV1RawExchange,
        mutation: impl FnOnce(&mut current::NativeReceipt),
    ) {
        let mut response: current::PeerResponse =
            serde_json::from_slice(&exchange.response).unwrap();
        mutation(response.receipt.as_mut().expect("successful fixture"));
        exchange.response = serde_json::to_vec(&response).unwrap();
    }

    fn mutate_payload(
        exchange: &mut CurrentEffectPeerV1RawExchange,
        mutation: impl FnOnce(&mut current::NativeReceiptPayload),
    ) {
        let mut response: current::PeerResponse =
            serde_json::from_slice(&exchange.response).unwrap();
        let receipt = response.receipt.as_mut().expect("successful fixture");
        mutation(&mut receipt.payload);
        *receipt = current::NativeReceipt::new(
            receipt.sequence,
            receipt.request_sha256.clone(),
            receipt.previous_receipt_sha256.clone(),
            receipt.payload.clone(),
        )
        .unwrap();
        exchange.response = serde_json::to_vec(&response).unwrap();
    }

    fn resign_payload(
        exchange: &mut CurrentEffectPeerV1RawExchange,
        payload: current::NativeReceiptPayload,
    ) {
        mutate_payload(exchange, |target| *target = payload);
    }
}
