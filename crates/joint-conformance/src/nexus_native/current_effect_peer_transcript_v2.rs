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
    committed: Option<(i64, u64, u64)>,
    terminal: bool,
    handoff_candidate: bool,
}

#[derive(Clone, Debug)]
struct CrashState {
    crashed_binding_epoch: u64,
    cohort: BTreeSet<(u64, u64, u64, u64)>,
}

#[derive(Clone, Debug)]
struct FreezeState {
    intent: current::NativePrepareIntent,
    payload: current::FreezePayload,
    cohort_clients: BTreeSet<u64>,
    freeze_generation: u64,
    frozen_scope_revision: u64,
    admission_frozen: bool,
}

#[derive(Default)]
struct ValidationState {
    config: Option<current::PeerConfig>,
    boot_incarnation: Option<u64>,
    supervisor: Option<(u64, u64)>,
    current_authority: Option<u64>,
    current_binding: Option<u64>,
    effects: BTreeMap<u64, EffectState>,
    native_effects: BTreeSet<(u64, u64)>,
    live_effects: usize,
    handoff_candidates: usize,
    committed_candidates: usize,
    pending_publications: BTreeSet<u64>,
    crash: Option<CrashState>,
    freeze: Option<FreezeState>,
    last_scope_revision: Option<u64>,
    ownership_decision: Option<(NeutralOwnershipBranch, current::NativeOwnershipDecision)>,
    thaw_source_recovery_required: Option<bool>,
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
            request.domain_revision != 0
                && request.binding_epoch != 0
                && request.binding_epoch != binding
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
            let effect = &state.effects[&selector.client_effect];
            if selector != value || effect.committed.is_some() || effect.terminal {
                return Err(failure(
                    exchange,
                    "prepare receipt does not echo a registered or idempotently prepared effect selector",
                ));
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
            validate_publication_ack(exchange, state, selector, value)?;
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
            validate_close_step(exchange, state, *decision, value, ownership)?;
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
                    unreachable!("close-step rejects non-commit progress")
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
    state.current_authority = Some(config.authority_epoch);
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
            handoff_candidate: true,
        },
    );
    state.live_effects += 1;
    state.handoff_candidates += 1;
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
            effect.committed =
                Some((request.result, request.domain_revision, value.commit_sequence));
            state.committed_candidates += 1;
        }
        Some(existing)
            if existing == (request.result, request.domain_revision, value.commit_sequence)
                && value.registry_replay => {}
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
    require_scope_bound_effect(exchange, state, request.client_effect, request.binding_epoch)?;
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
    state.live_effects = state
        .live_effects
        .checked_sub(1)
        .ok_or_else(|| failure(exchange, "completion underflowed live effects"))?;
    if value.publication_pending {
        state.pending_publications.insert(request.client_effect);
    } else {
        remove_handoff_candidate(exchange, state, request.client_effect)?;
    }
    remove_from_crash_recovery_cohort(exchange, state, request.client_effect)?;
    Ok(())
}

fn validate_publication_ack(
    exchange: usize,
    state: &mut ValidationState,
    selector: &current::EffectSelector,
    value: &current::EffectSelector,
) -> std::result::Result<(), ConformanceError> {
    require_scope_bound_effect(exchange, state, selector.client_effect, selector.binding_epoch)?;
    if selector != value || !state.pending_publications.remove(&selector.client_effect) {
        return Err(failure(exchange, "publication ACK does not clear an exact pending ticket"));
    }
    remove_handoff_candidate(exchange, state, selector.client_effect)
}

fn remove_handoff_candidate(
    exchange: usize,
    state: &mut ValidationState,
    client_effect: u64,
) -> std::result::Result<(), ConformanceError> {
    let effect = state
        .effects
        .get_mut(&client_effect)
        .ok_or_else(|| failure(exchange, "handoff candidate names unknown client effect"))?;
    if !effect.handoff_candidate {
        return Err(failure(exchange, "handoff candidate was already removed"));
    }
    effect.handoff_candidate = false;
    state.handoff_candidates = state
        .handoff_candidates
        .checked_sub(1)
        .ok_or_else(|| failure(exchange, "handoff candidate count underflow"))?;
    if effect.committed.is_some() {
        state.committed_candidates = state
            .committed_candidates
            .checked_sub(1)
            .ok_or_else(|| failure(exchange, "committed candidate count underflow"))?;
    }
    Ok(())
}

fn remove_from_crash_recovery_cohort(
    exchange: usize,
    state: &mut ValidationState,
    client_effect: u64,
) -> std::result::Result<(), ConformanceError> {
    let Some(crash) = state.crash.as_mut() else {
        return Ok(());
    };
    let before = crash.cohort.len();
    crash.cohort.retain(|member| member.0 != client_effect);
    if crash.cohort.len().checked_add(1) != Some(before) {
        return Err(failure(
            exchange,
            "terminal effect was not an exact member of the active crash recovery cohort",
        ));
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
    if state.ownership_decision.is_some_and(|(branch, _)| branch == NeutralOwnershipBranch::Commit)
    {
        return Err(failure(exchange, "successful service crash after handoff commit"));
    }
    let active_binding = state.current_binding.expect("session has binding");
    if request.binding_epoch != active_binding
        || state.supervisor != Some((request.supervisor_id, request.supervisor_generation))
        || value.scope_id != config.scope_id
        || value.scope_generation != config.scope_generation
        || value.supervisor_id != request.supervisor_id
        || value.supervisor_generation != request.supervisor_generation
        || value.previous_binding_epoch != active_binding
        || active_binding.checked_add(1) != Some(value.crashed_binding_epoch)
    {
        return Err(failure(exchange, "crash active service or exact next binding epoch mismatch"));
    }
    let mut cohort = BTreeSet::new();
    let mut observed_order = Vec::with_capacity(value.cohort.len());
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
        observed_order.push(identity);
    }
    let expected_cohort = state
        .effects
        .iter()
        .filter(|(_, effect)| !effect.terminal)
        .map(|(client_effect, effect)| {
            (
                *client_effect,
                effect.native_effect_id,
                effect.native_effect_generation,
                effect.binding_epoch,
            )
        })
        .collect::<BTreeSet<_>>();
    let mut expected_order = expected_cohort.iter().copied().collect::<Vec<_>>();
    expected_order.sort_unstable_by_key(|member| (member.1, member.2, member.0));
    if cohort != expected_cohort
        || observed_order != expected_order
        || cohort.len() != state.live_effects
    {
        return Err(failure(
            exchange,
            "crash cohort is not the complete live LEGACY recovery cohort",
        ));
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
    require_admission_open(exchange, state)?;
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
    let mut observed_order = Vec::with_capacity(value.adopted.len());
    for member in &value.adopted {
        let identity = (
            member.client_effect,
            member.native_effect_id,
            member.native_effect_generation,
            member.previous_binding_epoch,
        );
        if member.binding_epoch != value.binding_epoch || !adopted.insert(identity) {
            return Err(failure(exchange, "rebind adoption binding mismatch or duplicate"));
        }
        observed_order.push(identity);
    }
    let mut expected_order = crash.cohort.iter().copied().collect::<Vec<_>>();
    expected_order.sort_unstable_by_key(|member| (member.1, member.2, member.0));
    if adopted != crash.cohort || observed_order != expected_order {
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
    if let Some(existing) = state.freeze.as_ref() {
        if existing.intent != intent
            || state
                .ownership_decision
                .is_some_and(|(branch, _)| branch == NeutralOwnershipBranch::Abort)
        {
            return Err(failure(exchange, "successful freeze conflicts with existing handoff"));
        }
        let mut immutable = *value;
        immutable.readiness = existing.payload.readiness;
        if existing.payload != immutable
            || value.readiness != derived_handoff_readiness(state, &existing.cohort_clients)?
        {
            return Err(failure(
                exchange,
                "repeated freeze changed immutable context or misreported current readiness",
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
    let cohort_clients = state
        .effects
        .iter()
        .filter_map(|(client, effect)| effect.handoff_candidate.then_some(*client))
        .collect::<BTreeSet<_>>();
    if nonzero.contains(&0)
        || value.handoff_id != intent.handoff_id
        || value.boot_incarnation != state.boot_incarnation.expect("session has boot")
        || value.scope_id != config.scope_id
        || value.scope_generation != config.scope_generation
        || value.authority_epoch != config.authority_epoch
        || value.binding_epoch != state.current_binding.expect("session has binding")
        || value.frozen_scope_revision == 0
        || value.cohort_size != state.handoff_candidates
        || value.cohort_size != cohort_clients.len()
        || value.committed_at_freeze != state.committed_candidates
        || value.readiness != derived_handoff_readiness(state, &cohort_clients)?
    {
        return Err(failure(exchange, "freeze identity/context/cohort relationship mismatch"));
    }
    verify_prepare_ownership(exchange, intent, ownership)?;
    state.freeze = Some(FreezeState {
        intent,
        payload: *value,
        cohort_clients,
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

fn derived_handoff_readiness(
    state: &ValidationState,
    cohort: &BTreeSet<u64>,
) -> std::result::Result<current::NativeReadiness, ConformanceError> {
    let mut needs_abort = false;
    let mut publication_pending = false;
    for client in cohort {
        let effect = state
            .effects
            .get(client)
            .ok_or_else(|| ConformanceError::new("frozen cohort names unknown client effect"))?;
        publication_pending |= state.pending_publications.contains(client);
        needs_abort |= !effect.terminal && effect.committed.is_none();
    }
    Ok(if publication_pending {
        current::NativeReadiness::PublicationPending
    } else if needs_abort {
        current::NativeReadiness::NeedsAbort
    } else {
        current::NativeReadiness::ReadyToCommit
    })
}

fn validate_abort_uncommitted(
    exchange: usize,
    state: &mut ValidationState,
    value: &current::AbortProgressPayload,
) -> std::result::Result<(), ConformanceError> {
    let freeze = state
        .freeze
        .as_ref()
        .ok_or_else(|| failure(exchange, "abort-uncommitted has no freeze"))?;
    if !freeze.admission_frozen || state.ownership_decision.is_some() {
        return Err(failure(
            exchange,
            "abort-uncommitted after admission thaw or ownership decision",
        ));
    }
    let cohort = freeze.cohort_clients.clone();
    let mut eligible = cohort
        .iter()
        .filter_map(|client| {
            let effect = &state.effects[client];
            (!effect.terminal && effect.committed.is_none()).then_some((
                effect.native_effect_id,
                effect.native_effect_generation,
                *client,
            ))
        })
        .collect::<Vec<_>>();
    eligible.sort_unstable();
    if value.aborted != eligible.len() {
        return Err(failure(
            exchange,
            "abort count is not the complete currently eligible frozen set",
        ));
    }
    let aborted =
        eligible.into_iter().take(value.aborted).map(|(_, _, client)| client).collect::<Vec<_>>();
    let expected_publications = aborted
        .iter()
        .filter(|client| state.effects[client].publication_required)
        .copied()
        .collect::<Vec<_>>();
    if value.publication_effects != expected_publications {
        return Err(failure(
            exchange,
            "abort publication effects do not match eligible publication-required terminals",
        ));
    }
    for client in aborted {
        state.effects.get_mut(&client).expect("frozen effect exists").terminal = true;
        state.live_effects = state
            .live_effects
            .checked_sub(1)
            .ok_or_else(|| failure(exchange, "abort underflowed live effects"))?;
        if state.effects[&client].publication_required {
            if !state.pending_publications.insert(client) {
                return Err(failure(exchange, "abort duplicated pending publication"));
            }
        } else {
            remove_handoff_candidate(exchange, state, client)?;
        }
        remove_from_crash_recovery_cohort(exchange, state, client)?;
    }
    if value.readiness != derived_handoff_readiness(state, &cohort)? {
        return Err(failure(exchange, "abort readiness does not match frozen cohort state"));
    }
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
    if value.handoff_id != decision.handoff_id
        || value.freeze_generation != decision.freeze_generation
        || value.decision_position != decision.decision_position
    {
        return Err(failure(exchange, "thaw payload does not echo verified abort decision"));
    }
    let expected_recovery = state
        .thaw_source_recovery_required
        .unwrap_or_else(|| state.supervisor.is_none() || state.crash.is_some());
    if value.source_recovery_required != expected_recovery {
        return Err(failure(
            exchange,
            "thaw source_recovery_required does not match frozen service recovery state",
        ));
    }
    state.ownership_decision = Some((NeutralOwnershipBranch::Abort, decision));
    state.thaw_source_recovery_required = Some(expected_recovery);
    let freeze = state.freeze.as_mut().expect("validated above");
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
    let freeze = state
        .freeze
        .as_ref()
        .ok_or_else(|| failure(exchange, "ownership decision has no freeze"))?;
    let intent = freeze.intent;
    if decision.handoff_id != intent.handoff_id
        || decision.freeze_generation != freeze.freeze_generation
        || decision.log_identity != intent.log_identity
        || decision.decision_position <= intent.intent_position
        || decision.service_incarnation != intent.service_incarnation
        || decision.key_identity != intent.key_identity
        || decision.request_digest != intent.request_digest
        || match state.ownership_decision {
            None => !freeze.admission_frozen,
            Some((existing_branch, existing_decision)) => {
                existing_branch != branch || existing_decision != decision
            }
        }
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

fn validate_close_step(
    exchange: usize,
    state: &mut ValidationState,
    decision: current::NativeOwnershipDecision,
    value: &current::HandoffProgressPayload,
    ownership: &dyn NeutralOwnershipReceiptVerifier,
) -> std::result::Result<(), ConformanceError> {
    let first_commit = state.ownership_decision.is_none();
    validate_decision(exchange, state, decision, NeutralOwnershipBranch::Commit, ownership)?;
    if first_commit {
        let cohort = &state.freeze.as_ref().expect("validated decision has freeze").cohort_clients;
        if derived_handoff_readiness(state, cohort)? != current::NativeReadiness::ReadyToCommit {
            return Err(failure(
                exchange,
                "successful first close-step before frozen cohort was ready to commit",
            ));
        }
    }
    if matches!(
        value.status,
        current::NativeHandoffStatus::Frozen | current::NativeHandoffStatus::Aborted
    ) {
        return Err(failure(
            exchange,
            "close-step cannot return Frozen or Aborted after commit decision",
        ));
    }
    if first_commit {
        state.current_authority = Some(
            state
                .current_authority
                .expect("initialized handoff has authority")
                .checked_add(1)
                .ok_or_else(|| failure(exchange, "close authority epoch overflow"))?,
        );
    }
    state.ownership_decision = Some((NeutralOwnershipBranch::Commit, decision));
    validate_progress(exchange, state, value, true)
}

fn validate_progress(
    exchange: usize,
    state: &mut ValidationState,
    value: &current::HandoffProgressPayload,
    may_transition: bool,
) -> std::result::Result<(), ConformanceError> {
    require_session(exchange, state)?;
    let (freeze_generation, frozen_scope_revision, cohort) = {
        let freeze = state
            .freeze
            .as_ref()
            .ok_or_else(|| failure(exchange, "handoff progress has no freeze"))?;
        (freeze.freeze_generation, freeze.frozen_scope_revision, freeze.cohort_clients.clone())
    };
    if value.freeze_generation != freeze_generation
        || value.authority_epoch != state.current_authority.expect("session has authority")
        || value.binding_epoch != state.current_binding.expect("session has binding")
        || value.scope_revision < frozen_scope_revision
    {
        return Err(failure(
            exchange,
            "handoff progress freeze/authority/binding/revision mismatch",
        ));
    }
    if state.closed && value.status != current::NativeHandoffStatus::Closed {
        return Err(failure(exchange, "handoff status regressed after Closed"));
    }

    match value.status {
        current::NativeHandoffStatus::Frozen => {
            if state.ownership_decision.is_some()
                || value.readiness != Some(derived_handoff_readiness(state, &cohort)?)
                || value.native_effect.is_some()
                || value.publication_pending
                || value.terminal_manifest_digest.is_some()
            {
                return Err(failure(exchange, "Frozen progress option shape mismatch"));
            }
        }
        current::NativeHandoffStatus::Aborted => {
            if !state
                .ownership_decision
                .is_some_and(|(branch, _)| branch == NeutralOwnershipBranch::Abort)
            {
                return Err(failure(exchange, "Aborted progress lacks exact abort decision"));
            }
            require_empty_progress_options(exchange, value)?;
        }
        current::NativeHandoffStatus::Closing => {
            if !state
                .ownership_decision
                .is_some_and(|(branch, _)| branch == NeutralOwnershipBranch::Commit)
                || value.readiness.is_some()
                || value.terminal_manifest_digest.is_some()
            {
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
            if may_transition && value.native_effect.is_none() {
                return Err(failure(
                    exchange,
                    "close-step Closing must terminalize one named frozen effect",
                ));
            }
            if may_transition && let Some(client) = value.native_effect {
                let expected = cohort
                    .iter()
                    .filter_map(|candidate| {
                        let effect = &state.effects[candidate];
                        (!effect.terminal).then_some((
                            effect.native_effect_id,
                            effect.native_effect_generation,
                            *candidate,
                        ))
                    })
                    .min()
                    .map(|(_, _, candidate)| candidate);
                if expected != Some(client) {
                    return Err(failure(
                        exchange,
                        "Closing effect is not the next native-identity-ordered frozen member",
                    ));
                }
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
                state.live_effects = state
                    .live_effects
                    .checked_sub(1)
                    .ok_or_else(|| failure(exchange, "close-step underflowed live effects"))?;
                if value.publication_pending {
                    if !state.pending_publications.insert(client) {
                        return Err(failure(exchange, "close-step duplicated publication ticket"));
                    }
                } else {
                    remove_handoff_candidate(exchange, state, client)?;
                }
                remove_from_crash_recovery_cohort(exchange, state, client)?;
            }
        }
        current::NativeHandoffStatus::Retained => {
            if !state
                .ownership_decision
                .is_some_and(|(branch, _)| branch == NeutralOwnershipBranch::Commit)
            {
                return Err(failure(exchange, "Retained progress lacks exact commit decision"));
            }
            require_empty_progress_options(exchange, value)?;
        }
        current::NativeHandoffStatus::Closed => {
            if !state
                .ownership_decision
                .is_some_and(|(branch, _)| branch == NeutralOwnershipBranch::Commit)
            {
                return Err(failure(exchange, "Closed progress lacks exact commit decision"));
            }
            if value.readiness.is_some()
                || value.native_effect.is_some()
                || value.publication_pending
                || value.pending_publications != 0
                || value.live_effects != 0
                || value.terminal_manifest_digest.is_none_or(|digest| digest == 0)
                || (!state.closed && !may_transition)
                || !state.pending_publications.is_empty()
                || state.live_effects != 0
                || state.handoff_candidates != 0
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
    if value.live_effects != state.live_effects {
        return Err(failure(exchange, "reported live-effect count mismatch"));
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
    if state.freeze.as_ref().is_some_and(|freeze| freeze.admission_frozen) {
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
    require_scope_bound_effect(exchange, state, client_effect, binding_epoch)?;
    require_active_service(exchange, state)?;
    let current_binding = state.current_binding.expect("session has binding");
    if state.effects[&client_effect].binding_epoch != current_binding {
        return Err(failure(
            exchange,
            "successful effect command does not use adopted current binding",
        ));
    }
    Ok(())
}

fn require_scope_bound_effect(
    exchange: usize,
    state: &ValidationState,
    client_effect: u64,
    binding_epoch: u64,
) -> std::result::Result<(), ConformanceError> {
    require_session(exchange, state)?;
    let current_binding = state.current_binding.expect("session has binding");
    if binding_epoch == 0 || binding_epoch != current_binding {
        return Err(failure(
            exchange,
            "successful effect command does not use current scope binding",
        ));
    }
    if !state.effects.contains_key(&client_effect) {
        return Err(failure(exchange, "successful command names unknown client effect"));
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
    fn commit_registry_replay_under_a_new_request_id_matches_first_payload() {
        let transcript = commit_registry_replay_transcript(9, 8, 1, true);
        validate_current_nexus_effect_peer_v1_transcript(&transcript, &AllowOwnership).unwrap();
    }

    #[test]
    fn commit_registry_replay_mutations_against_first_payload_fail_closed() {
        for transcript in [
            commit_registry_replay_transcript(10, 8, 1, true),
            commit_registry_replay_transcript(9, 7, 1, true),
            commit_registry_replay_transcript(9, 8, 2, true),
            commit_registry_replay_transcript(9, 8, 1, false),
        ] {
            assert_invalid_contains(&transcript, "commit replay flag or prior commit mismatch");
        }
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
            report.dispositions.get(3),
            Some(&CurrentEffectPeerV1Disposition::ThawRequiresSourceRecovery)
        );
        assert_eq!(
            report.dispositions.last(),
            Some(&CurrentEffectPeerV1Disposition::AdapterLocalEvidence)
        );
    }

    #[test]
    fn crash_freeze_thaw_rebind_order_and_source_recovery_are_exact() {
        let recovery = abort_transcript(true);
        let verifier =
            ExpectOwnership::new([NeutralOwnershipBranch::Prepare, NeutralOwnershipBranch::Abort]);
        validate_current_nexus_effect_peer_v1_transcript(&recovery, &verifier).unwrap();

        let mut rebind_while_frozen = recovery[..3].to_vec();
        let mut chain = ReceiptChain::from_transcript(&rebind_while_frozen);
        rebind_while_frozen.push(rebind_empty_exchange(&mut chain, 90, 2));
        assert_invalid_contains(&rebind_while_frozen, "admission transition while frozen");

        let mut false_as_true = abort_transcript(false);
        mutate_payload(false_as_true.last_mut().unwrap(), |payload| {
            let current::NativeReceiptPayload::AdmissionThawed(value) = payload else {
                panic!("thaw payload")
            };
            value.source_recovery_required = true;
        });
        assert_invalid_contains(&false_as_true, "source_recovery_required");

        let mut true_as_false = recovery[..4].to_vec();
        mutate_payload(true_as_false.last_mut().unwrap(), |payload| {
            let current::NativeReceiptPayload::AdmissionThawed(value) = payload else {
                panic!("thaw payload")
            };
            value.source_recovery_required = false;
        });
        assert_invalid_contains(&true_as_false, "source_recovery_required");
    }

    #[test]
    fn exact_thaw_can_replay_under_a_new_request_id_after_recovery() {
        let mut transcript = abort_transcript(true);
        let mut chain = ReceiptChain::from_transcript(&transcript);
        transcript.push(chain.success(
            request(91, current::PeerCommand::Thaw(decision(10))),
            current::NativeReceiptPayload::AdmissionThawed(current::ThawPayload {
                handoff_id: 20,
                freeze_generation: 10,
                decision_position: 26,
                source_recovery_required: true,
            }),
        ));
        let verifier = ExpectOwnership::new([
            NeutralOwnershipBranch::Prepare,
            NeutralOwnershipBranch::Abort,
            NeutralOwnershipBranch::Abort,
        ]);
        validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();
    }

    #[test]
    fn crash_receipt_must_name_the_complete_live_legacy_cohort() {
        let mut chain = ReceiptChain::default();
        let config = config();
        let mut transcript = vec![initialize_exchange(&mut chain, 1, config)];
        transcript.push(register_exchange(&mut chain, 2, 50, 100, false, 1));
        transcript.push(register_exchange(&mut chain, 3, 60, 101, false, 1));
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
                    client_effect: 50,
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
                    client_effect: 50,
                    native_effect_id: 100,
                    native_effect_generation: 1,
                    previous_binding_epoch: 1,
                    binding_epoch: 2,
                }],
                recovery_remaining: 0,
            }),
        ));
        assert_invalid_contains(&transcript, "complete live LEGACY recovery cohort");

        let mut exact = transcript[..3].to_vec();
        let mut chain = ReceiptChain::from_transcript(&exact);
        exact.push(chain.success(
            request(
                40,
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
                cohort: vec![
                    current::CrashedEffectPayload {
                        client_effect: 50,
                        native_effect_id: 100,
                        native_effect_generation: 1,
                        binding_epoch: 1,
                    },
                    current::CrashedEffectPayload {
                        client_effect: 60,
                        native_effect_id: 101,
                        native_effect_generation: 1,
                        binding_epoch: 1,
                    },
                ],
            }),
        ));
        validate_current_nexus_effect_peer_v1_transcript(&exact, &AllowOwnership).unwrap();

        let mut reordered_crash = exact.clone();
        mutate_payload(reordered_crash.last_mut().unwrap(), |payload| {
            let current::NativeReceiptPayload::ServiceCrashed(value) = payload else {
                panic!("crash payload")
            };
            value.cohort.swap(0, 1);
        });
        assert_invalid_contains(&reordered_crash, "complete live LEGACY recovery cohort");

        let mut rebound = exact;
        let mut chain = ReceiptChain::from_transcript(&rebound);
        rebound.push(chain.success(
            request(
                41,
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
                adopted: vec![
                    current::AdoptedEffectPayload {
                        client_effect: 50,
                        native_effect_id: 100,
                        native_effect_generation: 1,
                        previous_binding_epoch: 1,
                        binding_epoch: 2,
                    },
                    current::AdoptedEffectPayload {
                        client_effect: 60,
                        native_effect_id: 101,
                        native_effect_generation: 1,
                        previous_binding_epoch: 1,
                        binding_epoch: 2,
                    },
                ],
                recovery_remaining: 0,
            }),
        ));
        validate_current_nexus_effect_peer_v1_transcript(&rebound, &AllowOwnership).unwrap();

        let mut reordered_rebind = rebound;
        mutate_payload(reordered_rebind.last_mut().unwrap(), |payload| {
            let current::NativeReceiptPayload::ServiceRebound(value) = payload else {
                panic!("rebind payload")
            };
            value.adopted.swap(0, 1);
        });
        assert_invalid_contains(&reordered_rebind, "exactly the crash old-binding");
    }

    #[test]
    fn terminal_publication_remains_in_freeze_cohort_until_ack() {
        let mut chain = ReceiptChain::default();
        let config = config();
        let selector = current::EffectSelector { client_effect: 50, binding_epoch: 1 };
        let mut transcript = vec![initialize_exchange(&mut chain, 1, config)];
        transcript.push(register_exchange(&mut chain, 2, 50, 100, true, 1));
        transcript.push(prepare_exchange(&mut chain, 3, selector));
        transcript.push(commit_exchange(&mut chain, 4, 50, 100, 1, 9, 1));
        transcript.push(complete_exchange(&mut chain, 5, 50, 1, 9, true));
        let mut pending_freeze = freeze_payload(10, 1);
        pending_freeze.cohort_size = 1;
        pending_freeze.committed_at_freeze = 1;
        pending_freeze.readiness = current::NativeReadiness::PublicationPending;
        transcript.push(chain.success(
            request(6, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(pending_freeze),
        ));
        let verifier = ExpectOwnership::new([NeutralOwnershipBranch::Prepare]);
        validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();

        let mut forged_ready = transcript.clone();
        mutate_payload(forged_ready.last_mut().unwrap(), |payload| {
            let current::NativeReceiptPayload::AdmissionFrozen(value) = payload else {
                panic!("freeze payload")
            };
            value.readiness = current::NativeReadiness::ReadyToCommit;
        });
        assert_invalid_contains(&forged_ready, "freeze identity/context/cohort relationship");

        transcript.push(chain.success(
            request(7, current::PeerCommand::AcknowledgePublication(selector)),
            current::NativeReceiptPayload::PublicationAcknowledged(selector),
        ));
        let mut ready_retry = pending_freeze;
        ready_retry.readiness = current::NativeReadiness::ReadyToCommit;
        transcript.push(chain.success(
            request(8, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(ready_retry),
        ));
        let verifier = ExpectOwnership::new([
            NeutralOwnershipBranch::Prepare,
            NeutralOwnershipBranch::Prepare,
        ]);
        validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();

        let mut after_abort = abort_transcript(false);
        let mut chain = ReceiptChain::from_transcript(&after_abort);
        after_abort.push(chain.success(
            request(90, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(freeze_payload(10, 1)),
        ));
        assert_invalid_contains(&after_abort, "conflicts with existing handoff");
    }

    #[test]
    fn zero_domain_revision_is_invalid_before_stale_binding_classification() {
        let prefix = commit_transcript()[..5].to_vec();
        let mut invalid_revision = prefix.clone();
        let chain = ReceiptChain::from_transcript(&invalid_revision);
        invalid_revision.push(chain.error(
            request(
                90,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect: 60,
                    binding_epoch: 1,
                    result: 8,
                    domain_revision: 0,
                }),
            ),
            "invalid-request",
        ));
        validate_current_nexus_effect_peer_v1_transcript(&invalid_revision, &AllowOwnership)
            .unwrap();

        let mut forged_stale = prefix;
        let chain = ReceiptChain::from_transcript(&forged_stale);
        forged_stale.push(chain.error(
            request(
                91,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect: 60,
                    binding_epoch: 1,
                    result: 8,
                    domain_revision: 0,
                }),
            ),
            "stale-binding",
        ));
        assert_invalid_contains(&forged_stale, "stale-binding response");
    }

    #[test]
    fn closed_requires_an_exact_commit_close_transition_and_quiescent_state() {
        let mut query_without_commit = abort_transcript(false)[..2].to_vec();
        let mut chain = ReceiptChain::from_transcript(&query_without_commit);
        let mut forged_closed = closed_progress(11, 0, 1);
        forged_closed.authority_epoch = 7;
        query_without_commit.push(chain.success(
            request(90, current::PeerCommand::Query),
            current::NativeReceiptPayload::HandoffQuery(forged_closed),
        ));
        assert_invalid_contains(&query_without_commit, "exact commit decision");

        let mut live_close = committed_frozen_transcript();
        let mut chain = ReceiptChain::from_transcript(&live_close);
        live_close.push(chain.success(
            request(90, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closed_progress(11, 0, 1)),
        ));
        assert_invalid_contains(&live_close, "exact terminal shape");

        let mut closing = committed_frozen_transcript();
        let mut chain = ReceiptChain::from_transcript(&closing);
        closing.push(chain.success(
            request(90, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closing_progress(
                11,
                Some(50),
                false,
                0,
                0,
            )),
        ));
        let verifier =
            ExpectOwnership::new([NeutralOwnershipBranch::Prepare, NeutralOwnershipBranch::Commit]);
        validate_current_nexus_effect_peer_v1_transcript(&closing, &verifier).unwrap();

        let mut forged_query_close = closing.clone();
        let mut chain = ReceiptChain::from_transcript(&forged_query_close);
        forged_query_close.push(chain.success(
            request(91, current::PeerCommand::Query),
            current::NativeReceiptPayload::HandoffQuery(closed_progress(12, 0, 1)),
        ));
        assert_invalid_contains(&forged_query_close, "exact terminal shape");

        let mut closed = closing.clone();
        let mut chain = ReceiptChain::from_transcript(&closed);
        closed.push(chain.success(
            request(92, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closed_progress(12, 0, 1)),
        ));
        let verifier = ExpectOwnership::new([
            NeutralOwnershipBranch::Prepare,
            NeutralOwnershipBranch::Commit,
            NeutralOwnershipBranch::Commit,
        ]);
        validate_current_nexus_effect_peer_v1_transcript(&closed, &verifier).unwrap();

        let mut regressed = closed;
        let mut chain = ReceiptChain::from_transcript(&regressed);
        regressed.push(chain.success(
            request(93, current::PeerCommand::Query),
            current::NativeReceiptPayload::HandoffQuery(closing_progress(12, None, false, 0, 0)),
        ));
        assert_invalid_contains(&regressed, "regressed after Closed");
    }

    #[test]
    fn close_step_decision_and_status_shapes_are_immutable_and_operation_exact() {
        let mut closing = committed_frozen_transcript();
        let mut chain = ReceiptChain::from_transcript(&closing);
        closing.push(chain.success(
            request(90, current::PeerCommand::CloseStep(decision(10))),
            current::NativeReceiptPayload::ClosureProgress(closing_progress(
                11,
                Some(50),
                false,
                0,
                0,
            )),
        ));
        let mut conflicting = closing;
        let mut chain = ReceiptChain::from_transcript(&conflicting);
        let mut other_decision = decision(10);
        other_decision.decision_position += 1;
        conflicting.push(chain.success(
            request(91, current::PeerCommand::CloseStep(other_decision)),
            current::NativeReceiptPayload::ClosureProgress(closed_progress(12, 0, 1)),
        ));
        assert_invalid_contains(&conflicting, "ownership decision does not bind");

        for progress in [
            current::HandoffProgressPayload {
                status: current::NativeHandoffStatus::Frozen,
                readiness: Some(current::NativeReadiness::ReadyToCommit),
                freeze_generation: 10,
                scope_revision: 11,
                authority_epoch: 7,
                binding_epoch: 1,
                live_effects: 0,
                pending_publications: 0,
                native_effect: None,
                publication_pending: false,
                terminal_manifest_digest: None,
            },
            current::HandoffProgressPayload {
                status: current::NativeHandoffStatus::Aborted,
                readiness: None,
                freeze_generation: 10,
                scope_revision: 11,
                authority_epoch: 7,
                binding_epoch: 1,
                live_effects: 0,
                pending_publications: 0,
                native_effect: None,
                publication_pending: false,
                terminal_manifest_digest: None,
            },
            closing_progress(11, None, false, 0, 0),
        ] {
            let mut transcript = abort_transcript(false)[..2].to_vec();
            let mut chain = ReceiptChain::from_transcript(&transcript);
            transcript.push(chain.success(
                request(90, current::PeerCommand::CloseStep(decision(10))),
                current::NativeReceiptPayload::ClosureProgress(progress),
            ));
            assert_invalid(&transcript);
        }

        let mut after_commit = commit_transcript()[..12].to_vec();
        let mut chain = ReceiptChain::from_transcript(&after_commit);
        after_commit.push(chain.success(
            request(94, current::PeerCommand::AbortUncommitted),
            current::NativeReceiptPayload::UncommittedAborted(current::AbortProgressPayload {
                aborted: 0,
                publication_effects: vec![],
                readiness: current::NativeReadiness::ReadyToCommit,
            }),
        ));
        assert_invalid_contains(&after_commit, "ownership decision");
    }

    #[test]
    fn abort_progress_consumes_the_exact_eligible_set_and_is_cumulative() {
        let mut chain = ReceiptChain::default();
        let config = config();
        let mut prefix = vec![initialize_exchange(&mut chain, 1, config)];
        prefix.push(register_exchange(&mut chain, 2, 50, 101, true, 1));
        prefix.push(register_exchange(&mut chain, 3, 60, 100, false, 1));
        let mut frozen = freeze_payload(10, 1);
        frozen.cohort_size = 2;
        frozen.readiness = current::NativeReadiness::NeedsAbort;
        prefix.push(chain.success(
            request(4, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(frozen),
        ));

        let exact_abort = current::AbortProgressPayload {
            aborted: 2,
            publication_effects: vec![50],
            readiness: current::NativeReadiness::PublicationPending,
        };
        let mut transcript = prefix.clone();
        transcript.push(chain.success(
            request(5, current::PeerCommand::AbortUncommitted),
            current::NativeReceiptPayload::UncommittedAborted(exact_abort.clone()),
        ));
        transcript.push(chain.success(
            request(6, current::PeerCommand::AbortUncommitted),
            current::NativeReceiptPayload::UncommittedAborted(current::AbortProgressPayload {
                aborted: 0,
                publication_effects: vec![],
                readiness: current::NativeReadiness::PublicationPending,
            }),
        ));
        let verifier = ExpectOwnership::new([NeutralOwnershipBranch::Prepare]);
        validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();

        for mutation in [
            current::AbortProgressPayload { aborted: 1, ..exact_abort.clone() },
            current::AbortProgressPayload { publication_effects: vec![60], ..exact_abort.clone() },
            current::AbortProgressPayload {
                readiness: current::NativeReadiness::ReadyToCommit,
                ..exact_abort.clone()
            },
        ] {
            let mut mutated = prefix.clone();
            let mut chain = ReceiptChain::from_transcript(&mutated);
            mutated.push(chain.success(
                request(5, current::PeerCommand::AbortUncommitted),
                current::NativeReceiptPayload::UncommittedAborted(mutation),
            ));
            assert_invalid(&mutated);
        }
    }

    #[test]
    fn committed_completion_and_publication_ack_are_valid_while_service_is_crashed() {
        let mut chain = ReceiptChain::default();
        let config = config();
        let selector = current::EffectSelector { client_effect: 50, binding_epoch: 1 };
        let mut transcript = vec![initialize_exchange(&mut chain, 1, config)];
        transcript.push(register_exchange(&mut chain, 2, 50, 100, true, 1));
        transcript.push(prepare_exchange(&mut chain, 3, selector));
        transcript.push(commit_exchange(&mut chain, 4, 50, 100, 1, 9, 1));
        transcript.push(chain.success(
            request(
                5,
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
                    client_effect: 50,
                    native_effect_id: 100,
                    native_effect_generation: 1,
                    binding_epoch: 1,
                }],
            }),
        ));
        transcript.push(complete_exchange(&mut chain, 6, 50, 2, 9, true));
        let rebound_selector = current::EffectSelector { client_effect: 50, binding_epoch: 2 };
        transcript.push(chain.success(
            request(7, current::PeerCommand::AcknowledgePublication(rebound_selector)),
            current::NativeReceiptPayload::PublicationAcknowledged(rebound_selector),
        ));
        transcript.push(chain.success(
            request(8, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(freeze_payload(10, 2)),
        ));
        transcript.push(chain.success(
            request(9, current::PeerCommand::Thaw(decision(10))),
            current::NativeReceiptPayload::AdmissionThawed(current::ThawPayload {
                handoff_id: 20,
                freeze_generation: 10,
                decision_position: 26,
                source_recovery_required: true,
            }),
        ));
        transcript.push(rebind_empty_exchange(&mut chain, 10, 2));
        let verifier =
            ExpectOwnership::new([NeutralOwnershipBranch::Prepare, NeutralOwnershipBranch::Abort]);
        validate_current_nexus_effect_peer_v1_transcript(&transcript, &verifier).unwrap();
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

        let mut skipped_epoch = canonical[..4].to_vec();
        mutate_payload(&mut skipped_epoch[3], |payload| {
            let current::NativeReceiptPayload::ServiceCrashed(value) = payload else {
                panic!("crash payload")
            };
            value.crashed_binding_epoch = 3;
        });
        assert_invalid(&skipped_epoch);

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
                authority_epoch: 8,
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
        let mut transcript = vec![chain.success(
            request(1, current::PeerCommand::Initialize(config)),
            current::NativeReceiptPayload::Initialized(current::InitializedPayload {
                process_id: 1000,
                boot_incarnation: 1,
                config,
            }),
        )];
        let (freeze_request_id, binding_epoch) = if source_recovery_required {
            transcript.push(chain.success(
                request(
                    2,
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
                    cohort: vec![],
                }),
            ));
            (3, 2)
        } else {
            (2, 1)
        };
        transcript.push(chain.success(
            request(freeze_request_id, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(freeze_payload(10, binding_epoch)),
        ));
        transcript.push(chain.success(
            request(freeze_request_id + 1, current::PeerCommand::Thaw(decision(10))),
            current::NativeReceiptPayload::AdmissionThawed(current::ThawPayload {
                handoff_id: 20,
                freeze_generation: 10,
                decision_position: 26,
                source_recovery_required,
            }),
        ));
        if source_recovery_required {
            transcript.push(chain.success(
                request(
                    freeze_request_id + 2,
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
                    adopted: vec![],
                    recovery_remaining: 0,
                }),
            ));
        }
        transcript
    }

    fn commit_registry_replay_transcript(
        replay_commit_sequence: u64,
        replay_result: i64,
        replay_domain_revision: u64,
        registry_replay: bool,
    ) -> Vec<CurrentEffectPeerV1RawExchange> {
        let mut chain = ReceiptChain::default();
        let config = config();
        let selector = current::EffectSelector { client_effect: 50, binding_epoch: 1 };
        let mut transcript = vec![initialize_exchange(&mut chain, 1, config)];
        transcript.push(register_exchange(&mut chain, 2, 50, 100, false, 1));
        transcript.push(prepare_exchange(&mut chain, 3, selector));
        transcript.push(commit_exchange(&mut chain, 4, 50, 100, 1, 8, 1));
        transcript.push(chain.success(
            request(
                5,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect: 50,
                    binding_epoch: 1,
                    result: replay_result,
                    domain_revision: replay_domain_revision,
                }),
            ),
            current::NativeReceiptPayload::EffectCommitted(current::CommittedPayload {
                client_effect: 50,
                native_effect_id: 100,
                binding_epoch: 1,
                commit_sequence: replay_commit_sequence,
                result: replay_result,
                domain_revision: replay_domain_revision,
                registry_replay,
            }),
        ));
        transcript
    }

    fn committed_frozen_transcript() -> Vec<CurrentEffectPeerV1RawExchange> {
        let mut chain = ReceiptChain::default();
        let config = config();
        let selector = current::EffectSelector { client_effect: 50, binding_epoch: 1 };
        let mut transcript = vec![initialize_exchange(&mut chain, 1, config)];
        transcript.push(register_exchange(&mut chain, 2, 50, 100, false, 1));
        transcript.push(prepare_exchange(&mut chain, 3, selector));
        transcript.push(commit_exchange(&mut chain, 4, 50, 100, 1, 9, 1));
        let mut frozen = freeze_payload(10, 1);
        frozen.cohort_size = 1;
        frozen.committed_at_freeze = 1;
        transcript.push(chain.success(
            request(5, current::PeerCommand::Freeze(prepare_intent())),
            current::NativeReceiptPayload::AdmissionFrozen(frozen),
        ));
        transcript
    }

    fn initialize_exchange(
        chain: &mut ReceiptChain,
        request_id: u64,
        config: current::PeerConfig,
    ) -> CurrentEffectPeerV1RawExchange {
        chain.success(
            request(request_id, current::PeerCommand::Initialize(config)),
            current::NativeReceiptPayload::Initialized(current::InitializedPayload {
                process_id: 1000,
                boot_incarnation: 1,
                config,
            }),
        )
    }

    fn register_exchange(
        chain: &mut ReceiptChain,
        request_id: u64,
        client_effect: u64,
        native_effect_id: u64,
        publication_required: bool,
        binding_epoch: u64,
    ) -> CurrentEffectPeerV1RawExchange {
        chain.success(
            request(
                request_id,
                current::PeerCommand::Register(current::RegisterEffect {
                    client_effect,
                    operation_class: 51,
                    syscall_number: 52,
                    syscall_arguments: [0; 6],
                    credit_units: 1,
                    publication_required,
                }),
            ),
            current::NativeReceiptPayload::EffectRegistered(current::RegisteredPayload {
                client_effect,
                native_effect_id,
                native_effect_generation: 1,
                authority_epoch: 7,
                binding_epoch,
            }),
        )
    }

    fn prepare_exchange(
        chain: &mut ReceiptChain,
        request_id: u64,
        selector: current::EffectSelector,
    ) -> CurrentEffectPeerV1RawExchange {
        chain.success(
            request(request_id, current::PeerCommand::Prepare(selector)),
            current::NativeReceiptPayload::EffectPrepared(selector),
        )
    }

    fn commit_exchange(
        chain: &mut ReceiptChain,
        request_id: u64,
        client_effect: u64,
        native_effect_id: u64,
        binding_epoch: u64,
        result: i64,
        domain_revision: u64,
    ) -> CurrentEffectPeerV1RawExchange {
        chain.success(
            request(
                request_id,
                current::PeerCommand::Commit(current::CommitEffect {
                    client_effect,
                    binding_epoch,
                    result,
                    domain_revision,
                }),
            ),
            current::NativeReceiptPayload::EffectCommitted(current::CommittedPayload {
                client_effect,
                native_effect_id,
                binding_epoch,
                commit_sequence: 9,
                result,
                domain_revision,
                registry_replay: false,
            }),
        )
    }

    fn complete_exchange(
        chain: &mut ReceiptChain,
        request_id: u64,
        client_effect: u64,
        binding_epoch: u64,
        result: i64,
        publication_pending: bool,
    ) -> CurrentEffectPeerV1RawExchange {
        chain.success(
            request(
                request_id,
                current::PeerCommand::Complete(current::CompleteEffect {
                    client_effect,
                    binding_epoch,
                    result,
                }),
            ),
            current::NativeReceiptPayload::EffectCompleted(current::CompletedPayload {
                client_effect,
                binding_epoch,
                terminal_sequence: 10,
                publication_pending,
            }),
        )
    }

    fn rebind_empty_exchange(
        chain: &mut ReceiptChain,
        request_id: u64,
        binding_epoch: u64,
    ) -> CurrentEffectPeerV1RawExchange {
        chain.success(
            request(
                request_id,
                current::PeerCommand::RebindService(current::RebindService {
                    crashed_binding_epoch: binding_epoch,
                    replacement_supervisor_id: 13,
                    replacement_supervisor_generation: 2,
                }),
            ),
            current::NativeReceiptPayload::ServiceRebound(current::ServiceReboundPayload {
                scope_id: 10,
                scope_generation: 1,
                supervisor_id: 13,
                supervisor_generation: 2,
                binding_epoch,
                adopted: vec![],
                recovery_remaining: 0,
            }),
        )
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
            authority_epoch: 8,
            binding_epoch,
            live_effects: 0,
            pending_publications,
            native_effect: None,
            publication_pending: false,
            terminal_manifest_digest: Some(99),
        }
    }

    fn closing_progress(
        scope_revision: u64,
        native_effect: Option<u64>,
        publication_pending: bool,
        live_effects: usize,
        pending_publications: usize,
    ) -> current::HandoffProgressPayload {
        current::HandoffProgressPayload {
            status: current::NativeHandoffStatus::Closing,
            readiness: None,
            freeze_generation: 10,
            scope_revision,
            authority_epoch: 8,
            binding_epoch: 1,
            live_effects,
            pending_publications,
            native_effect,
            publication_pending,
            terminal_manifest_digest: None,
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

    fn assert_invalid_contains(transcript: &[CurrentEffectPeerV1RawExchange], detail: &str) {
        let error = validate_current_nexus_effect_peer_v1_transcript(transcript, &AllowOwnership)
            .expect_err("mutated transcript unexpectedly validated");
        assert!(
            error.to_string().contains(detail),
            "expected error containing {detail:?}, observed {error}",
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
