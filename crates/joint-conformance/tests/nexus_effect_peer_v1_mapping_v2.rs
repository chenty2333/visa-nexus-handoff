use joint_conformance::{
    ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256,
    ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256,
    NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SCHEMA, load_nexus_effect_peer_native_v1_freeze,
    load_nexus_effect_peer_native_v1_refinement_v2, load_verified_nexus_effect_peer_mapping_v2,
};
use sha2::{Digest as _, Sha256};

const CONTRACT: &[u8] =
    include_bytes!("../../../specs/joint-handoff/nexus-effect-peer-native-v1-refinement-v2.toml");
const FREEZE: &[u8] =
    include_bytes!("../../../specs/joint-handoff/nexus-effect-peer-native-v1-freeze.json");

#[test]
fn current_nexus_native_v1_is_bound_separately_from_neutral_and_historical_v1() {
    let contract = load_nexus_effect_peer_native_v1_refinement_v2().unwrap();
    assert_eq!(contract.schema, NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SCHEMA);
    assert_eq!(
        contract.neutral_wire.sha256,
        "29d9fff455b1697ef80959b22862668ca7e09c6bf077812362c265013daad040"
    );
    assert_eq!(
        contract.historical_refinement.sha256,
        "f054fa08d48b7eed8fef18c274a464f66443410e6698474ff721bfb1a6b5cbf5"
    );
    assert_eq!(contract.historical_refinement.operation_count, 12);
    assert_eq!(
        contract.nexus_wire.freeze_introduced_revision,
        "cb773539401107efe7a7ad036b80ff40d8ec305c"
    );
    assert_eq!(contract.nexus_wire.source_revision, "a8c73f2f889825efa58e1fc43d9178ca06017882");
    assert_eq!(contract.nexus_wire.source_describe, "v0.1.0-46-ga8c73f2");
    assert_eq!(contract.nexus_wire.release_status, "not-contained-in-a-Nexus-release-tag");
    assert_eq!(contract.nexus_wire.operation_count, 14);
    assert_eq!(contract.nexus_wire.receipt_kind_count, 14);
    assert!(!contract.qualification.adapter_qualification);
    assert!(!contract.qualification.ownership_truth_source);
    assert!(!contract.qualification.canonical_snapshot_recomputed_by_neutral);
    assert!(contract.qualification.source_derived_codec_validation);
    assert!(contract.qualification.local_transcript_fixture_validation);
    assert!(!contract.qualification.upstream_native_fixture_execution);

    let verified = load_verified_nexus_effect_peer_mapping_v2().unwrap();
    assert_eq!(verified.contract(), &contract);
    assert_eq!(verified.freeze(), &load_nexus_effect_peer_native_v1_freeze().unwrap());

    assert_eq!(sha256(CONTRACT), ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256);
    assert_eq!(sha256(FREEZE), ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256);
}

#[test]
fn exact_fourteen_operation_and_receipt_population_maps_crash_rebind_and_binding_epoch() {
    let contract = load_nexus_effect_peer_native_v1_refinement_v2().unwrap();
    let freeze = load_nexus_effect_peer_native_v1_freeze().unwrap();

    assert_eq!(freeze.operations.len(), 14);
    assert_eq!(freeze.receipt_kinds.len(), 14);
    assert_eq!(freeze.operations[6..8], ["crash-service", "rebind-service"]);
    assert_eq!(freeze.receipt_kinds[6..8], ["service-crashed", "service-rebound"]);

    assert_eq!(
        contract.operation("crash-service").unwrap().projection_target,
        "adapter-local-binding-transition"
    );
    assert_eq!(
        contract.operation("rebind-service").unwrap().projection_target,
        "adapter-local-binding-transition"
    );
    assert_eq!(
        contract.operation("freeze").unwrap().projection_target,
        "neutral-operation:effect-freeze"
    );
    assert_eq!(
        contract.receipt("service-crashed").unwrap().projection_target,
        "adapter-local-verified-context"
    );
    assert_eq!(
        contract.receipt("service-rebound").unwrap().result,
        "candidate-exact-adoption-requires-zero-recovery-remaining"
    );
    assert_eq!(
        contract.receipt("effect-completed").unwrap().result,
        "candidate-kernel-terminal-current-binding-publication-may-remain"
    );
    assert!(contract.operation("future-operation").is_err());
    assert!(contract.receipt("future-receipt").is_err());

    let bound_fields = contract
        .binding_rules
        .iter()
        .flat_map(|rule| rule.native_fields.iter())
        .collect::<Vec<_>>();
    for required in [
        "initialize.body.authority_epoch",
        "initialized.value.config.authority_epoch",
        "admission-frozen.value.authority_epoch",
        "closure-progress.value.authority_epoch",
        "handoff-query.value.authority_epoch",
        "prepare.body.binding_epoch",
        "commit.body.binding_epoch",
        "complete.body.binding_epoch",
        "acknowledge-publication.body.binding_epoch",
        "effect-committed.value.result",
        "effect-committed.value.domain_revision",
        "effect-committed.value.commit_sequence",
        "effect-committed.value.registry_replay",
        "crash-service.body.binding_epoch",
        "rebind-service.body.crashed_binding_epoch",
        "service-crashed.value.crashed_binding_epoch",
        "service-rebound.value.binding_epoch",
        "service-rebound.value.adopted[].previous_binding_epoch",
        "service-rebound.value.adopted[].binding_epoch",
    ] {
        assert!(bound_fields.iter().any(|field| field.as_str() == required));
    }

    assert_eq!(
        contract.operation("prepare").unwrap().result,
        "evidence-only-current-binding-idempotent-for-active-uncommitted-selector"
    );
    assert_eq!(
        contract.receipt("effect-prepared").unwrap().result,
        "candidate-prepared-current-binding-idempotent-new-request-id"
    );
    assert!(contract.binding_rules.iter().any(|rule| {
        rule.verified_mapping_context == "adapter-local-scope-authority-context"
            && rule.rule
                == "nonzero-seed-stable-before-commit-close-and-exactly-one-successor-after-first-commit-close"
    }));
    assert!(contract.binding_rules.iter().any(|rule| {
        rule.verified_mapping_context == "adapter-local-effect-commit-replay"
            && rule.rule
                == "first-success-retained-and-new-request-id-success-requires-registry-replay-with-exact-result-domain-revision-commit-sequence-match"
    }));
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
