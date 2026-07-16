use joint_conformance::{
    ACCEPTED_NEXUS_NATIVE_V1_REFINEMENT_SHA256, MappingDisposition, NativeFreezeContext,
    NativeFreezePayload, NativeHandoffProgressPayload, NativeHandoffStatus,
    NativeInitializedPayload, NativeOwnershipDecision, NativePeerCommand, NativePeerConfig,
    NativePeerRequest, NativePeerResponse, NativePrepareIntent, NativeProcessIdentity,
    NativeReadiness, NativeReceipt, NativeReceiptKind, NativeReceiptPayload, NativeResponseStatus,
    NativeThawPayload, NativeToNeutralProjection, NeutralToNativeProjection, ProjectionDomain,
    RawNativeExchange, load_nexus_native_v1_refinement, native_context_sha256,
    parse_nexus_native_v1_refinement, project_native_u64_to_neutral_identity,
    project_neutral_to_native_u64, validate_native_to_neutral_projections,
    validate_neutral_to_native_projections, validate_nexus_native_transcript,
    validate_process_continuity,
};
use serde::Serialize;
use sha2::{Digest as _, Sha256};

const CONTRACT: &[u8] =
    include_bytes!("../../../specs/joint-handoff/nexus-native-v1-refinement.toml");
const VALIDATION_DOC: &str = include_str!("../../../docs/VALIDATION.md");
const REQUEST_SCHEMA: &str = "nexus.effect-peer.request.v1";
const RESPONSE_SCHEMA: &str = "nexus.effect-peer.response.v1";
const RECEIPT_SCHEMA: &str = "nexus.effect-peer.native-receipt.v1";
const AUTHENTICATION_BOUNDARY: &str = "sha256-integrity-only-not-authenticity";

#[test]
fn canonical_contract_freezes_field_mapping_and_sixteen_plus_one_boundary() {
    let contract = load_nexus_native_v1_refinement().unwrap();
    assert_eq!(contract.normative_case_count, 16);
    assert_eq!(contract.supplemental_case_count, 1);
    assert_eq!(contract.registry_binding.normative_case_count, 16);
    assert_eq!(contract.registry_binding.supplemental_case_count, 1);
    assert!(!contract.adapter_qualification);
    assert!(!contract.ownership_truth_source);
    assert!(!contract.registry_binding.native_v1_full_registry_qualified);
    assert_eq!(contract.identity_mappings.len(), 13);
    assert_eq!(contract.digest_mappings.len(), 5);
    assert_eq!(contract.context_mappings.len(), 12);
    assert_eq!(contract.readiness_mappings.len(), 4);
    assert_eq!(contract.status_mappings.len(), 5);
    assert_eq!(contract.operation_mappings.len(), 12);
    assert_eq!(contract.unsupported.len(), 3);
    assert_eq!(sha256(CONTRACT), ACCEPTED_NEXUS_NATIVE_V1_REFINEMENT_SHA256);
}

#[test]
fn canonical_validation_doc_names_current_machine_contract_digest() {
    const LABEL: &str = "The accepted machine-contract SHA-256 is\n";
    assert_eq!(VALIDATION_DOC.matches(LABEL).count(), 1);
    let (_, declared) = VALIDATION_DOC.split_once(LABEL).unwrap();
    let declared = declared.lines().next().unwrap();
    assert_eq!(declared, format!("`{ACCEPTED_NEXUS_NATIVE_V1_REFINEMENT_SHA256}`;"));
}

#[test]
fn contract_parser_rejects_claim_mapping_and_capability_drift() {
    for changed in [
        replace_once("schema =", "verified = true\nschema ="),
        replace_once("adapter_qualification = false", "adapter_qualification = true"),
        replace_once("ownership_truth_source = false", "ownership_truth_source = true"),
        replace_once("normative_case_count = 16", "normative_case_count = 15"),
        replace_once("promotes_native_digest = false", "promotes_native_digest = true"),
        replace_once(
            "frozen_scope_revision = \"u64-zero-valid-for-new-empty-scope\"",
            "frozen_scope_revision = \"nonzero-only\"",
        ),
        replace_once("native = \"retained\"", "native = \"closed\""),
        replace_once("feature = \"service-rebind\"", "feature = \"service-recovery\""),
    ] {
        assert!(parse_nexus_native_v1_refinement(changed.as_bytes()).is_err());
    }

    let missing_mapping = String::from_utf8(CONTRACT.to_vec()).unwrap().replace(
        "\n[[readiness_mapping]]\nnative = \"blocked-retained\"\nneutral = \"blocked\"\nresult = \"emit-nexus-freeze-blocked\"\n",
        "\n",
    );
    assert!(parse_nexus_native_v1_refinement(missing_mapping.as_bytes()).is_err());

    let missing_unsupported = String::from_utf8(CONTRACT.to_vec()).unwrap().replace(
        "\n[[unsupported]]\nfeature = \"postcommit-retained-tombstone-recovery\"\ncase_id = \"supplemental-postcommit-retained-tombstone\"\nnormative = false\nnative_signal = \"handoff-status-retained\"\nrequired_result = \"destination-inactive-recovery-required-no-neutral-receipt\"\n",
        "\n",
    );
    assert!(parse_nexus_native_v1_refinement(missing_unsupported.as_bytes()).is_err());
}

#[test]
fn projections_are_domain_separated_and_context_is_recomputable() {
    let source = [0x5a; 16];
    let handoff = project_neutral_to_native_u64(ProjectionDomain::HandoffId, &source).unwrap();
    let effect = project_neutral_to_native_u64(ProjectionDomain::ClientEffectId, &source).unwrap();
    assert_ne!(handoff, effect);
    assert_eq!(
        handoff,
        project_neutral_to_native_u64(ProjectionDomain::HandoffId, &source).unwrap()
    );
    assert!(project_neutral_to_native_u64(ProjectionDomain::HandoffId, &[]).is_err());
    assert!(project_neutral_to_native_u64(ProjectionDomain::RegistryInstance, &source).is_err());
    let neutral_to_native = [
        NeutralToNativeProjection {
            domain: ProjectionDomain::HandoffId,
            neutral_bytes: source.to_vec(),
            native_value: handoff,
        },
        NeutralToNativeProjection {
            domain: ProjectionDomain::ClientEffectId,
            neutral_bytes: source.to_vec(),
            native_value: effect,
        },
    ];
    validate_neutral_to_native_projections(&neutral_to_native).unwrap();
    let mut wrong_projection = neutral_to_native.clone();
    wrong_projection[0].native_value ^= 1;
    assert!(validate_neutral_to_native_projections(&wrong_projection).is_err());

    let registry =
        project_native_u64_to_neutral_identity(ProjectionDomain::RegistryInstance, 17).unwrap();
    let scope = project_native_u64_to_neutral_identity(ProjectionDomain::ScopeId, 17).unwrap();
    assert_ne!(registry, scope);
    assert!(project_native_u64_to_neutral_identity(ProjectionDomain::RegistryInstance, 0).is_err());
    assert!(project_native_u64_to_neutral_identity(ProjectionDomain::HandoffId, 17).is_err());
    validate_native_to_neutral_projections(&[
        NativeToNeutralProjection {
            domain: ProjectionDomain::RegistryInstance,
            native_value: 17,
            neutral_identity: registry,
        },
        NativeToNeutralProjection {
            domain: ProjectionDomain::ScopeId,
            native_value: 17,
            neutral_identity: scope,
        },
    ])
    .unwrap();

    let context = NativeFreezeContext {
        registry_instance: 1,
        boot_incarnation: 2,
        scope_id: 3,
        scope_generation: 4,
        authority_epoch: 5,
        binding_epoch: 6,
        frozen_scope_revision: 7,
        freeze_generation: 8,
        cohort_digest: 9,
        classification_digest: 10,
    };
    let digest = native_context_sha256(context).unwrap();
    assert_eq!(digest, native_context_sha256(context).unwrap());
    assert!(
        native_context_sha256(NativeFreezeContext { frozen_scope_revision: 0, ..context }).is_ok()
    );
    assert_ne!(
        digest,
        native_context_sha256(NativeFreezeContext { binding_epoch: 11, ..context }).unwrap()
    );
    assert!(native_context_sha256(NativeFreezeContext { scope_id: 0, ..context }).is_err());
}

#[test]
fn empty_scope_zero_revision_is_valid_but_progress_cannot_regress_to_zero() {
    let (initialize, initialized_receipt) = success(
        request(1, NativePeerCommand::Initialize(config())),
        NativeReceiptPayload::Initialized(NativeInitializedPayload {
            process_id: 500,
            boot_incarnation: 600,
            config: config(),
        }),
        1,
        None,
    );
    let mut empty_freeze = freeze_payload(NativeReadiness::ReadyToCommit);
    empty_freeze.frozen_scope_revision = 0;
    let (freeze, frozen_receipt) = success(
        request(2, NativePeerCommand::Freeze(intent())),
        NativeReceiptPayload::AdmissionFrozen(empty_freeze),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );
    let mut empty_query = progress(NativeHandoffStatus::Frozen);
    empty_query.readiness = Some(NativeReadiness::ReadyToCommit);
    empty_query.scope_revision = 0;
    let (query, _) = success(
        request(3, NativePeerCommand::Query),
        NativeReceiptPayload::HandoffQuery(empty_query),
        3,
        Some(&frozen_receipt.receipt_sha256),
    );
    validate_nexus_native_transcript(&[initialize.clone(), freeze, query]).unwrap();

    let mut impossible_nonempty_freeze = freeze_payload(NativeReadiness::NeedsAbort);
    impossible_nonempty_freeze.frozen_scope_revision = 0;
    impossible_nonempty_freeze.cohort_size = 1;
    let (freeze, _) = success(
        request(2, NativePeerCommand::Freeze(intent())),
        NativeReceiptPayload::AdmissionFrozen(impossible_nonempty_freeze),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );
    assert!(validate_nexus_native_transcript(&[initialize.clone(), freeze]).is_err());

    let mut nonempty_freeze = freeze_payload(NativeReadiness::ReadyToCommit);
    nonempty_freeze.frozen_scope_revision = 1;
    let (freeze, frozen_receipt) = success(
        request(2, NativePeerCommand::Freeze(intent())),
        NativeReceiptPayload::AdmissionFrozen(nonempty_freeze),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );
    let mut regressed_query = progress(NativeHandoffStatus::Frozen);
    regressed_query.readiness = Some(NativeReadiness::ReadyToCommit);
    regressed_query.scope_revision = 0;
    let (query, _) = success(
        request(3, NativePeerCommand::Query),
        NativeReceiptPayload::HandoffQuery(regressed_query),
        3,
        Some(&frozen_receipt.receipt_sha256),
    );
    assert!(validate_nexus_native_transcript(&[initialize, freeze, query]).is_err());
}

#[test]
fn transcript_recomputes_raw_chain_and_exact_replay() {
    let (initialize, initialized_receipt) = success(
        request(1, NativePeerCommand::Initialize(config())),
        NativeReceiptPayload::Initialized(NativeInitializedPayload {
            process_id: 500,
            boot_incarnation: 600,
            config: config(),
        }),
        1,
        None,
    );
    let intent = intent();
    let (freeze, frozen_receipt) = success(
        request(2, NativePeerCommand::Freeze(intent)),
        NativeReceiptPayload::AdmissionFrozen(freeze_payload(NativeReadiness::ReadyToCommit)),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );
    let decision = decision();
    let (close, closed_receipt) = success(
        request(3, NativePeerCommand::CloseStep(decision)),
        NativeReceiptPayload::ClosureProgress(progress(NativeHandoffStatus::Closed)),
        3,
        Some(&frozen_receipt.receipt_sha256),
    );
    let replay = close.clone();
    let report = validate_nexus_native_transcript(&[initialize, freeze, close, replay]).unwrap();
    assert_eq!(report.successful_receipts, 3);
    assert_eq!(report.last_receipt_sha256, closed_receipt.receipt_sha256);
    assert_eq!(
        report.dispositions,
        [
            MappingDisposition::EvidenceOnly,
            MappingDisposition::FreezeReady,
            MappingDisposition::Closure,
        ]
    );
    assert_eq!(
        report.process,
        NativeProcessIdentity {
            process_id: 500,
            boot_incarnation: 600,
            registry_instance: Some(700),
        }
    );
}

#[test]
fn transcript_rejects_digest_parent_sequence_and_replay_mutations() {
    let (initialize, initialized_receipt) = success(
        request(1, NativePeerCommand::Initialize(config())),
        NativeReceiptPayload::Initialized(NativeInitializedPayload {
            process_id: 500,
            boot_incarnation: 600,
            config: config(),
        }),
        1,
        None,
    );
    let (freeze, _) = success(
        request(2, NativePeerCommand::Freeze(intent())),
        NativeReceiptPayload::AdmissionFrozen(freeze_payload(NativeReadiness::ReadyToCommit)),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );

    let mut bad_payload = freeze.clone();
    replace_response(&mut bad_payload, |response| {
        let receipt = response.receipt.as_mut().unwrap();
        let NativeReceiptPayload::AdmissionFrozen(value) = &mut receipt.payload else {
            panic!("expected freeze")
        };
        value.scope_generation += 1;
    });
    assert!(validate_nexus_native_transcript(&[initialize.clone(), bad_payload]).is_err());

    let mut bad_parent = freeze.clone();
    replace_response(&mut bad_parent, |response| {
        response.receipt.as_mut().unwrap().previous_receipt_sha256 = Some("1".repeat(64));
    });
    assert!(validate_nexus_native_transcript(&[initialize.clone(), bad_parent]).is_err());

    let mut bad_sequence = freeze.clone();
    replace_response(&mut bad_sequence, |response| {
        response.receipt.as_mut().unwrap().sequence = 9;
    });
    assert!(validate_nexus_native_transcript(&[initialize.clone(), bad_sequence]).is_err());

    let mut changed_replay = freeze.clone();
    replace_response(&mut changed_replay, |response| {
        response.receipt.as_mut().unwrap().receipt_sha256 = "2".repeat(64);
    });
    assert!(
        validate_nexus_native_transcript(&[initialize.clone(), freeze.clone(), changed_replay])
            .is_err()
    );

    let mut noncanonical = initialize.clone();
    noncanonical.request_line.insert(0, b' ');
    assert!(validate_nexus_native_transcript(&[noncanonical]).is_err());

    let mut unknown = initialize;
    let body =
        std::str::from_utf8(&unknown.request_line[..unknown.request_line.len() - 1]).unwrap();
    unknown.request_line = format!("{{\"unknown\":true,{}\n", &body[1..]).into_bytes();
    assert!(validate_nexus_native_transcript(&[unknown]).is_err());
}

#[test]
fn request_id_conflict_is_failure_atomic_and_does_not_advance_chain() {
    let (initialize, initialized_receipt) = success(
        request(1, NativePeerCommand::Initialize(config())),
        NativeReceiptPayload::Initialized(NativeInitializedPayload {
            process_id: 500,
            boot_incarnation: 600,
            config: config(),
        }),
        1,
        None,
    );
    let freeze_request = request(2, NativePeerCommand::Freeze(intent()));
    let (freeze, frozen_receipt) = success(
        freeze_request,
        NativeReceiptPayload::AdmissionFrozen(freeze_payload(NativeReadiness::ReadyToCommit)),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );
    let conflict = error(request(2, NativePeerCommand::Query), "request-id-conflict");
    let (close, closed_receipt) = success(
        request(3, NativePeerCommand::CloseStep(decision())),
        NativeReceiptPayload::ClosureProgress(progress(NativeHandoffStatus::Closed)),
        3,
        Some(&frozen_receipt.receipt_sha256),
    );
    let report =
        validate_nexus_native_transcript(&[initialize.clone(), freeze, conflict, close]).unwrap();
    assert_eq!(report.successful_receipts, 3);
    assert_eq!(report.last_receipt_sha256, closed_receipt.receipt_sha256);

    let first_use_conflict = error(request(9, NativePeerCommand::Query), "request-id-conflict");
    assert!(validate_nexus_native_transcript(&[initialize, first_use_conflict]).is_err());
}

#[test]
fn retained_and_process_replacement_fail_closed_without_closure() {
    let (initialize, initialized_receipt) = success(
        request(1, NativePeerCommand::Initialize(config())),
        NativeReceiptPayload::Initialized(NativeInitializedPayload {
            process_id: 500,
            boot_incarnation: 600,
            config: config(),
        }),
        1,
        None,
    );
    let (freeze, frozen_receipt) = success(
        request(2, NativePeerCommand::Freeze(intent())),
        NativeReceiptPayload::AdmissionFrozen(freeze_payload(NativeReadiness::ReadyToCommit)),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );
    let (retained, retained_receipt) = success(
        request(3, NativePeerCommand::CloseStep(decision())),
        NativeReceiptPayload::ClosureProgress(progress(NativeHandoffStatus::Retained)),
        3,
        Some(&frozen_receipt.receipt_sha256),
    );
    let report =
        validate_nexus_native_transcript(&[initialize.clone(), freeze.clone(), retained.clone()])
            .unwrap();
    assert_eq!(report.dispositions.last(), Some(&MappingDisposition::UnsupportedRetained));
    assert!(!report.dispositions.contains(&MappingDisposition::Closure));

    let (later_closed, _) = success(
        request(4, NativePeerCommand::CloseStep(decision())),
        NativeReceiptPayload::ClosureProgress(progress(NativeHandoffStatus::Closed)),
        4,
        Some(&retained_receipt.receipt_sha256),
    );
    assert!(
        validate_nexus_native_transcript(&[
            initialize.clone(),
            freeze.clone(),
            retained.clone(),
            later_closed,
        ])
        .is_err()
    );

    let same = report.process;
    assert!(validate_process_continuity(same, same).is_err());
    assert!(
        validate_process_continuity(same, NativeProcessIdentity { process_id: 501, ..same },)
            .is_err()
    );
    assert!(
        validate_process_continuity(same, NativeProcessIdentity { boot_incarnation: 601, ..same },)
            .is_err()
    );
}

#[test]
fn decision_order_branch_and_recovery_obligation_fail_closed() {
    let (initialize, initialized_receipt) = success(
        request(1, NativePeerCommand::Initialize(config())),
        NativeReceiptPayload::Initialized(NativeInitializedPayload {
            process_id: 500,
            boot_incarnation: 600,
            config: config(),
        }),
        1,
        None,
    );
    let (freeze, frozen_receipt) = success(
        request(2, NativePeerCommand::Freeze(intent())),
        NativeReceiptPayload::AdmissionFrozen(freeze_payload(NativeReadiness::ReadyToCommit)),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );

    let mut stale_decision = decision();
    stale_decision.decision_position = intent().intent_position;
    let (stale_close, _) = success(
        request(3, NativePeerCommand::CloseStep(stale_decision)),
        NativeReceiptPayload::ClosureProgress(progress(NativeHandoffStatus::Closed)),
        3,
        Some(&frozen_receipt.receipt_sha256),
    );
    assert!(
        validate_nexus_native_transcript(&[initialize.clone(), freeze.clone(), stale_close,])
            .is_err()
    );

    let (thaw, thaw_receipt) = success(
        request(3, NativePeerCommand::Thaw(decision())),
        NativeReceiptPayload::AdmissionThawed(NativeThawPayload {
            handoff_id: intent().handoff_id,
            freeze_generation: freeze_payload(NativeReadiness::ReadyToCommit).freeze_generation,
            decision_position: decision().decision_position,
            source_recovery_required: true,
        }),
        3,
        Some(&frozen_receipt.receipt_sha256),
    );
    let thaw_report =
        validate_nexus_native_transcript(&[initialize.clone(), freeze.clone(), thaw.clone()])
            .unwrap();
    assert_eq!(thaw_report.dispositions.last(), Some(&MappingDisposition::UnsupportedRebind));

    let (close_after_thaw, _) = success(
        request(4, NativePeerCommand::CloseStep(decision())),
        NativeReceiptPayload::ClosureProgress(progress(NativeHandoffStatus::Closed)),
        4,
        Some(&thaw_receipt.receipt_sha256),
    );
    assert!(
        validate_nexus_native_transcript(&[initialize, freeze, thaw, close_after_thaw]).is_err()
    );
}

#[test]
fn progress_requires_exact_epoch_revision_and_status_shape() {
    let (initialize, initialized_receipt) = success(
        request(1, NativePeerCommand::Initialize(config())),
        NativeReceiptPayload::Initialized(NativeInitializedPayload {
            process_id: 500,
            boot_incarnation: 600,
            config: config(),
        }),
        1,
        None,
    );
    let (freeze, frozen_receipt) = success(
        request(2, NativePeerCommand::Freeze(intent())),
        NativeReceiptPayload::AdmissionFrozen(freeze_payload(NativeReadiness::ReadyToCommit)),
        2,
        Some(&initialized_receipt.receipt_sha256),
    );

    let mut wrong_authority = progress(NativeHandoffStatus::Closed);
    wrong_authority.authority_epoch = config().authority_epoch;
    let mut stale_revision = progress(NativeHandoffStatus::Closed);
    stale_revision.scope_revision =
        freeze_payload(NativeReadiness::ReadyToCommit).frozen_scope_revision;
    let mut closed_with_effect = progress(NativeHandoffStatus::Closed);
    closed_with_effect.native_effect = Some(1);
    let mut ready_but_still_frozen = progress(NativeHandoffStatus::Frozen);
    ready_but_still_frozen.readiness = Some(NativeReadiness::ReadyToCommit);
    ready_but_still_frozen.scope_revision =
        freeze_payload(NativeReadiness::ReadyToCommit).frozen_scope_revision;

    for invalid in [wrong_authority, stale_revision, closed_with_effect, ready_but_still_frozen] {
        let (close, _) = success(
            request(3, NativePeerCommand::CloseStep(decision())),
            NativeReceiptPayload::ClosureProgress(invalid),
            3,
            Some(&frozen_receipt.receipt_sha256),
        );
        assert!(
            validate_nexus_native_transcript(&[initialize.clone(), freeze.clone(), close]).is_err()
        );
    }
}

fn config() -> NativePeerConfig {
    NativePeerConfig {
        scope_id: 10,
        scope_generation: 11,
        authority_epoch: 12,
        binding_epoch: 13,
        supervisor_id: 14,
        supervisor_generation: 15,
        task_id: 16,
        task_generation: 17,
        credit_class: 1,
        credit_limit: 18,
    }
}

fn intent() -> NativePrepareIntent {
    NativePrepareIntent {
        handoff_id: 20,
        log_identity: 21,
        intent_position: 22,
        service_incarnation: 23,
        key_identity: 24,
        request_digest: 25,
    }
}

fn decision() -> NativeOwnershipDecision {
    let intent = intent();
    NativeOwnershipDecision {
        handoff_id: intent.handoff_id,
        freeze_generation: 800,
        log_identity: intent.log_identity,
        decision_position: 26,
        service_incarnation: intent.service_incarnation,
        key_identity: intent.key_identity,
        request_digest: intent.request_digest,
    }
}

fn freeze_payload(readiness: NativeReadiness) -> NativeFreezePayload {
    NativeFreezePayload {
        handoff_id: intent().handoff_id,
        registry_instance: 700,
        boot_incarnation: 600,
        scope_id: config().scope_id,
        scope_generation: config().scope_generation,
        authority_epoch: config().authority_epoch,
        binding_epoch: config().binding_epoch,
        frozen_scope_revision: 701,
        freeze_generation: 800,
        cohort_digest: 900,
        classification_digest: 901,
        cohort_size: 0,
        committed_at_freeze: 0,
        readiness,
    }
}

fn progress(status: NativeHandoffStatus) -> NativeHandoffProgressPayload {
    NativeHandoffProgressPayload {
        status,
        readiness: None,
        freeze_generation: 800,
        scope_revision: 702,
        authority_epoch: match status {
            NativeHandoffStatus::Frozen | NativeHandoffStatus::Aborted => 12,
            NativeHandoffStatus::Closing
            | NativeHandoffStatus::Retained
            | NativeHandoffStatus::Closed => 13,
        },
        binding_epoch: 13,
        live_effects: 0,
        pending_publications: 0,
        native_effect: None,
        publication_pending: false,
        terminal_manifest_digest: match status {
            NativeHandoffStatus::Closed => Some(902),
            _ => None,
        },
    }
}

fn request(request_id: u64, command: NativePeerCommand) -> NativePeerRequest {
    NativePeerRequest { schema: REQUEST_SCHEMA.into(), request_id, command }
}

fn success(
    request: NativePeerRequest,
    payload: NativeReceiptPayload,
    sequence: u64,
    parent: Option<&str>,
) -> (RawNativeExchange, NativeReceipt) {
    let request_bytes = serde_json::to_vec(&request).unwrap();
    let payload_sha256 = sha256(&serde_json::to_vec(&payload).unwrap());
    let request_sha256 = sha256(&request_bytes);
    let kind = payload_kind(&payload);
    let input = ReceiptDigestInput {
        schema: RECEIPT_SCHEMA,
        sequence,
        kind,
        request_sha256: &request_sha256,
        previous_receipt_sha256: parent,
        payload_sha256: &payload_sha256,
        authentication_boundary: AUTHENTICATION_BOUNDARY,
        payload: &payload,
    };
    let receipt_sha256 = sha256(&serde_json::to_vec(&input).unwrap());
    let receipt = NativeReceipt {
        schema: RECEIPT_SCHEMA.into(),
        sequence,
        kind,
        request_sha256,
        previous_receipt_sha256: parent.map(str::to_owned),
        payload_sha256,
        authentication_boundary: AUTHENTICATION_BOUNDARY.into(),
        payload,
        receipt_sha256,
    };
    let response = NativePeerResponse {
        schema: RESPONSE_SCHEMA.into(),
        request_id: request.request_id,
        status: NativeResponseStatus::Ok,
        receipt: Some(receipt.clone()),
        error: None,
    };
    (exchange(request, response), receipt)
}

fn error(request: NativePeerRequest, code: &str) -> RawNativeExchange {
    let response = NativePeerResponse {
        schema: RESPONSE_SCHEMA.into(),
        request_id: request.request_id,
        status: NativeResponseStatus::Error,
        receipt: None,
        error: Some(joint_conformance::NativeError {
            code: code.into(),
            detail: "rejected without transition".into(),
        }),
    };
    exchange(request, response)
}

fn exchange(request: NativePeerRequest, response: NativePeerResponse) -> RawNativeExchange {
    RawNativeExchange { request_line: line(&request), response_line: line(&response) }
}

fn line(value: &impl Serialize) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(value).unwrap();
    bytes.push(b'\n');
    bytes
}

fn replace_response(
    exchange: &mut RawNativeExchange,
    mutate: impl FnOnce(&mut NativePeerResponse),
) {
    let mut response: NativePeerResponse =
        serde_json::from_slice(&exchange.response_line[..exchange.response_line.len() - 1])
            .unwrap();
    mutate(&mut response);
    exchange.response_line = line(&response);
}

fn payload_kind(payload: &NativeReceiptPayload) -> NativeReceiptKind {
    match payload {
        NativeReceiptPayload::Initialized(_) => NativeReceiptKind::Initialized,
        NativeReceiptPayload::EffectRegistered(_) => NativeReceiptKind::EffectRegistered,
        NativeReceiptPayload::EffectPrepared(_) => NativeReceiptKind::EffectPrepared,
        NativeReceiptPayload::EffectCommitted(_) => NativeReceiptKind::EffectCommitted,
        NativeReceiptPayload::EffectCompleted(_) => NativeReceiptKind::EffectCompleted,
        NativeReceiptPayload::PublicationAcknowledged(_) => {
            NativeReceiptKind::PublicationAcknowledged
        }
        NativeReceiptPayload::AdmissionFrozen(_) => NativeReceiptKind::AdmissionFrozen,
        NativeReceiptPayload::UncommittedAborted(_) => NativeReceiptKind::UncommittedAborted,
        NativeReceiptPayload::AdmissionThawed(_) => NativeReceiptKind::AdmissionThawed,
        NativeReceiptPayload::ClosureProgress(_) => NativeReceiptKind::ClosureProgress,
        NativeReceiptPayload::HandoffQuery(_) => NativeReceiptKind::HandoffQuery,
        NativeReceiptPayload::Shutdown => NativeReceiptKind::Shutdown,
    }
}

fn replace_once(from: &str, to: &str) -> String {
    String::from_utf8(CONTRACT.to_vec()).unwrap().replacen(from, to, 1)
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Serialize)]
struct ReceiptDigestInput<'a> {
    schema: &'static str,
    sequence: u64,
    kind: NativeReceiptKind,
    request_sha256: &'a str,
    previous_receipt_sha256: Option<&'a str>,
    payload_sha256: &'a str,
    authentication_boundary: &'static str,
    payload: &'a NativeReceiptPayload,
}
