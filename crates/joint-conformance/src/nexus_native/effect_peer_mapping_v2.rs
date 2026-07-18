use serde::Deserialize;

use crate::{ConformanceError, Result, sha256};

pub const NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SCHEMA: &str =
    "visa-nexus-handoff.nexus-effect-peer-native-v1-refinement.v2";
pub const ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256: &str =
    "18e66054d7a76004d7df19e7137a7c8e36749abd3cdcef0e93b21f4596f788d9";
pub const ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256: &str =
    "d9bec4547eb0d09a081033e619bb16179c36d992db2b754659594831e21737d2";

const CONTRACT_BYTES: &[u8] = include_bytes!(
    "../../../../specs/joint-handoff/nexus-effect-peer-native-v1-refinement-v2.toml"
);
const FREEZE_BYTES: &[u8] =
    include_bytes!("../../../../specs/joint-handoff/nexus-effect-peer-native-v1-freeze.json");

const OPERATIONS: &[&str] = &[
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
];

const RECEIPT_KINDS: &[&str] = &[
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
];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NexusEffectPeerNativeV1RefinementV2 {
    pub schema: String,
    pub contract_id: String,
    pub status: String,
    pub mapping_kind: String,
    pub neutral_wire: NeutralWireBinding,
    pub historical_refinement: HistoricalRefinementBinding,
    pub nexus_wire: NexusWireBinding,
    pub qualification: QualificationBoundary,
    #[serde(rename = "binding_rule")]
    pub binding_rules: Vec<BindingRule>,
    #[serde(rename = "operation_mapping")]
    pub operation_mappings: Vec<OperationMappingV2>,
    #[serde(rename = "receipt_mapping")]
    pub receipt_mappings: Vec<ReceiptMappingV2>,
}

/// Source-locked mapping and freeze contract after digest and cross-binding
/// verification. Raw parsers remain crate-private so callers cannot mistake a
/// semantically parseable mutation for the pinned mapping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedNexusEffectPeerMappingV2 {
    contract: NexusEffectPeerNativeV1RefinementV2,
    freeze: NexusEffectPeerNativeV1Freeze,
}

impl VerifiedNexusEffectPeerMappingV2 {
    pub const fn contract(&self) -> &NexusEffectPeerNativeV1RefinementV2 {
        &self.contract
    }

    pub const fn freeze(&self) -> &NexusEffectPeerNativeV1Freeze {
        &self.freeze
    }
}

impl NexusEffectPeerNativeV1RefinementV2 {
    pub fn operation(&self, native: &str) -> Result<&OperationMappingV2> {
        unique_mapping(&self.operation_mappings, native, |mapping| &mapping.native)
    }

    pub fn receipt(&self, native: &str) -> Result<&ReceiptMappingV2> {
        unique_mapping(&self.receipt_mappings, native, |mapping| &mapping.native)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeutralWireBinding {
    pub schema: String,
    pub sha256: String,
    pub role: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoricalRefinementBinding {
    pub schema: String,
    pub sha256: String,
    pub status: String,
    pub operation_count: usize,
    pub receipt_kind_count: usize,
    pub supersession: String,
    pub interpretation: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NexusWireBinding {
    pub repository: String,
    pub freeze_introduced_revision: String,
    pub source_revision: String,
    pub source_tree: String,
    pub effect_peer_tree: String,
    pub source_describe: String,
    pub release_status: String,
    pub freeze_contract_path: String,
    pub freeze_contract_sha256: String,
    pub mirror_role: String,
    pub freeze_contract_schema: String,
    pub freeze_contract_id: String,
    pub freeze_status: String,
    pub protocol_major: u32,
    pub request_schema: String,
    pub response_schema: String,
    pub receipt_schema: String,
    pub authentication_boundary: String,
    pub canonical_snapshot_sha256: String,
    pub wire_source_sha256: String,
    pub freeze_test_source_sha256: String,
    pub operation_count: usize,
    pub receipt_kind_count: usize,
    pub canonical_snapshot_recomputation: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualificationBoundary {
    pub adapter_qualification: bool,
    pub ownership_truth_source: bool,
    pub native_authenticity: bool,
    pub canonical_snapshot_recomputed_by_neutral: bool,
    pub source_derived_codec_validation: bool,
    pub local_transcript_fixture_validation: bool,
    pub upstream_native_fixture_execution: bool,
    pub scope: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindingRule {
    pub native_fields: Vec<String>,
    pub verified_mapping_context: String,
    pub rule: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationMappingV2 {
    pub native: String,
    pub projection_target: String,
    pub result: String,
    pub ownership_input: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptMappingV2 {
    pub native: String,
    pub projection_target: String,
    pub result: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NexusEffectPeerNativeV1Freeze {
    pub schema: String,
    pub contract_id: String,
    pub status: String,
    pub protocol_major: u32,
    pub transport: String,
    pub canonical_encoding: String,
    pub request_schema: String,
    pub response_schema: String,
    pub receipt_schema: String,
    pub authentication_boundary: String,
    pub canonical_snapshot_sha256: String,
    pub operations: Vec<String>,
    pub receipt_kinds: Vec<String>,
    pub change_policy: NexusWireChangePolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NexusWireChangePolicy {
    pub additive_v1_changes_allowed: bool,
    pub compatible_bugfixes: String,
    pub new_capabilities: String,
    pub extension_requirement: String,
}

pub fn load_nexus_effect_peer_native_v1_refinement_v2()
-> Result<NexusEffectPeerNativeV1RefinementV2> {
    Ok(load_verified_nexus_effect_peer_mapping_v2()?.contract)
}

pub fn load_verified_nexus_effect_peer_mapping_v2() -> Result<VerifiedNexusEffectPeerMappingV2> {
    crate::load_wire_contract()?;
    super::contract::load_nexus_native_v1_refinement()?;
    let observed = sha256(CONTRACT_BYTES);
    if observed != ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256 {
        return Err(ConformanceError::new(format!(
            "current Nexus native-v1 refinement v2 digest drifted: expected {}, observed {observed}",
            ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SHA256
        )));
    }
    let contract = parse_nexus_effect_peer_native_v1_refinement_v2(CONTRACT_BYTES)?;
    let freeze = load_nexus_effect_peer_native_v1_freeze()?;
    validate_cross_binding(&contract, &freeze)?;
    Ok(VerifiedNexusEffectPeerMappingV2 { contract, freeze })
}

pub(crate) fn parse_nexus_effect_peer_native_v1_refinement_v2(
    bytes: &[u8],
) -> Result<NexusEffectPeerNativeV1RefinementV2> {
    let text = std::str::from_utf8(bytes).map_err(|error| {
        ConformanceError::new(format!(
            "current Nexus native-v1 refinement v2 is not UTF-8: {error}"
        ))
    })?;
    let contract: NexusEffectPeerNativeV1RefinementV2 = toml::from_str(text)?;
    validate_contract(&contract)?;
    Ok(contract)
}

pub fn load_nexus_effect_peer_native_v1_freeze() -> Result<NexusEffectPeerNativeV1Freeze> {
    let observed = sha256(FREEZE_BYTES);
    if observed != ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256 {
        return Err(ConformanceError::new(format!(
            "current Nexus native-v1 freeze digest drifted: expected {}, observed {observed}",
            ACCEPTED_NEXUS_EFFECT_PEER_NATIVE_V1_FREEZE_SHA256
        )));
    }
    parse_nexus_effect_peer_native_v1_freeze(FREEZE_BYTES)
}

pub(crate) fn parse_nexus_effect_peer_native_v1_freeze(
    bytes: &[u8],
) -> Result<NexusEffectPeerNativeV1Freeze> {
    let freeze: NexusEffectPeerNativeV1Freeze = serde_json::from_slice(bytes)?;
    validate_freeze(&freeze)?;
    Ok(freeze)
}

fn validate_contract(contract: &NexusEffectPeerNativeV1RefinementV2) -> Result<()> {
    if contract.schema != NEXUS_EFFECT_PEER_NATIVE_V1_REFINEMENT_V2_SCHEMA
        || contract.contract_id != "current-nexus-effect-peer-native-v1-to-neutral-wire-v1"
        || contract.status != "candidate-unqualified"
        || contract.mapping_kind != "version-bound-field-level-projection"
        || contract.neutral_wire != accepted_neutral_wire()
        || contract.historical_refinement != accepted_historical_refinement()
        || contract.nexus_wire != accepted_nexus_wire()
        || contract.qualification != accepted_qualification()
    {
        return Err(ConformanceError::new(
            "current Nexus native-v1 refinement v2 header, version binding, or qualification boundary drifted",
        ));
    }
    if contract.binding_rules != accepted_binding_rules()
        || contract.operation_mappings != accepted_operation_mappings()
        || contract.receipt_mappings != accepted_receipt_mappings()
    {
        return Err(ConformanceError::new(
            "current Nexus native-v1 refinement v2 mapping population drifted",
        ));
    }
    Ok(())
}

fn validate_freeze(freeze: &NexusEffectPeerNativeV1Freeze) -> Result<()> {
    if freeze.schema != "nexus.effect-peer.wire-freeze.v1"
        || freeze.contract_id != "nexus-effect-peer-native-v1"
        || freeze.status != "frozen"
        || freeze.protocol_major != 1
        || freeze.transport != "bounded-json-lines-lf"
        || freeze.canonical_encoding != "serde-struct-field-order-compact-json"
        || freeze.request_schema != "nexus.effect-peer.request.v1"
        || freeze.response_schema != "nexus.effect-peer.response.v1"
        || freeze.receipt_schema != "nexus.effect-peer.native-receipt.v1"
        || freeze.authentication_boundary != "sha256-integrity-only-not-authenticity"
        || freeze.canonical_snapshot_sha256
            != "036bfa21c9c1359755d9cf9a8223e39b7ea1d4793bf4fa948efbf75c9fa52b08"
        || freeze.operations != strings(OPERATIONS)
        || freeze.receipt_kinds != strings(RECEIPT_KINDS)
        || freeze.change_policy != accepted_change_policy()
    {
        return Err(ConformanceError::new(
            "current Nexus native-v1 freeze contract drifted from the exact 14-operation/receipt contract",
        ));
    }
    Ok(())
}

fn validate_cross_binding(
    contract: &NexusEffectPeerNativeV1RefinementV2,
    freeze: &NexusEffectPeerNativeV1Freeze,
) -> Result<()> {
    let mapped_operations = contract
        .operation_mappings
        .iter()
        .map(|mapping| mapping.native.as_str())
        .collect::<Vec<_>>();
    let mapped_receipts =
        contract.receipt_mappings.iter().map(|mapping| mapping.native.as_str()).collect::<Vec<_>>();
    if contract.nexus_wire.freeze_contract_schema != freeze.schema
        || contract.nexus_wire.freeze_contract_id != freeze.contract_id
        || contract.nexus_wire.freeze_status != freeze.status
        || contract.nexus_wire.protocol_major != freeze.protocol_major
        || contract.nexus_wire.request_schema != freeze.request_schema
        || contract.nexus_wire.response_schema != freeze.response_schema
        || contract.nexus_wire.receipt_schema != freeze.receipt_schema
        || contract.nexus_wire.authentication_boundary != freeze.authentication_boundary
        || contract.nexus_wire.canonical_snapshot_sha256 != freeze.canonical_snapshot_sha256
        || contract.nexus_wire.operation_count != freeze.operations.len()
        || contract.nexus_wire.receipt_kind_count != freeze.receipt_kinds.len()
        || mapped_operations != freeze.operations.iter().map(String::as_str).collect::<Vec<_>>()
        || mapped_receipts != freeze.receipt_kinds.iter().map(String::as_str).collect::<Vec<_>>()
    {
        return Err(ConformanceError::new(
            "current Nexus native-v1 refinement v2 does not match its pinned freeze contract",
        ));
    }
    Ok(())
}

fn unique_mapping<'a, T>(
    mappings: &'a [T],
    native: &str,
    field: impl Fn(&T) -> &String,
) -> Result<&'a T> {
    let mut matches = mappings.iter().filter(|mapping| field(mapping) == native);
    let first = matches
        .next()
        .ok_or_else(|| ConformanceError::new(format!("native mapping is absent for {native}")))?;
    if matches.next().is_some() {
        return Err(ConformanceError::new(format!("native mapping is ambiguous for {native}")));
    }
    Ok(first)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn accepted_neutral_wire() -> NeutralWireBinding {
    NeutralWireBinding {
        schema: "visa-nexus-handoff.wire-contract.v1".into(),
        sha256: "29d9fff455b1697ef80959b22862668ca7e09c6bf077812362c265013daad040".into(),
        role: "composition-contract-not-upstream-state-machine".into(),
    }
}

fn accepted_historical_refinement() -> HistoricalRefinementBinding {
    HistoricalRefinementBinding {
        schema: "visa-nexus-handoff.nexus-native-v1-refinement.v1".into(),
        sha256: "f054fa08d48b7eed8fef18c274a464f66443410e6698474ff721bfb1a6b5cbf5".into(),
        status: "historical-self-contained-contract".into(),
        operation_count: 12,
        receipt_kind_count: 12,
        supersession: "new-version-no-retroactive-rewrite".into(),
        interpretation: "does-not-bind-current-nexus-effect-peer-freeze-contract".into(),
    }
}

fn accepted_nexus_wire() -> NexusWireBinding {
    NexusWireBinding {
        repository: "https://github.com/chenty2333/Nexus".into(),
        freeze_introduced_revision: "cb773539401107efe7a7ad036b80ff40d8ec305c".into(),
        source_revision: "a8c73f2f889825efa58e1fc43d9178ca06017882".into(),
        source_tree: "0c0dc4f370d76a9ad0c87fe2141d74ac7de5316c".into(),
        effect_peer_tree: "ddc462b4bd4ce80267c66bebeede14faf40d2da5".into(),
        source_describe: "v0.1.0-46-ga8c73f2".into(),
        release_status: "not-contained-in-a-Nexus-release-tag".into(),
        freeze_contract_path: "status/effect-peer-native-v1.json".into(),
        freeze_contract_sha256: "d9bec4547eb0d09a081033e619bb16179c36d992db2b754659594831e21737d2"
            .into(),
        mirror_role: "byte-for-byte-source-lock-not-upstream-release-artifact".into(),
        freeze_contract_schema: "nexus.effect-peer.wire-freeze.v1".into(),
        freeze_contract_id: "nexus-effect-peer-native-v1".into(),
        freeze_status: "frozen".into(),
        protocol_major: 1,
        request_schema: "nexus.effect-peer.request.v1".into(),
        response_schema: "nexus.effect-peer.response.v1".into(),
        receipt_schema: "nexus.effect-peer.native-receipt.v1".into(),
        authentication_boundary: "sha256-integrity-only-not-authenticity".into(),
        canonical_snapshot_sha256:
            "036bfa21c9c1359755d9cf9a8223e39b7ea1d4793bf4fa948efbf75c9fa52b08".into(),
        wire_source_sha256: "bb28e9712e30a0c1812726ae6b5c520446c0540f7d37b7b1ed14a2a83d3fd97e"
            .into(),
        freeze_test_source_sha256:
            "800687c20503c07470eef605387929bc9446bb69c3dd1c2cf1f7b473114a59a9".into(),
        operation_count: 14,
        receipt_kind_count: 14,
        canonical_snapshot_recomputation: "requires-upstream-exported-corpus".into(),
    }
}

fn accepted_qualification() -> QualificationBoundary {
    QualificationBoundary {
        adapter_qualification: false,
        ownership_truth_source: false,
        native_authenticity: false,
        canonical_snapshot_recomputed_by_neutral: false,
        source_derived_codec_validation: true,
        local_transcript_fixture_validation: true,
        upstream_native_fixture_execution: false,
        scope: "source-derived-codec-local-oracle-and-pinned-producer-capture-replay-only".into(),
    }
}

fn accepted_change_policy() -> NexusWireChangePolicy {
    NexusWireChangePolicy {
        additive_v1_changes_allowed: false,
        compatible_bugfixes: "preserve-all-frozen-v1-serde-shapes-and-semantics".into(),
        new_capabilities: "new-major-version-or-explicit-versioned-extension".into(),
        extension_requirement: "distinct-schema-identifiers-and-independent-freeze-contract".into(),
    }
}

fn accepted_binding_rules() -> Vec<BindingRule> {
    vec![
        binding_rule(
            &["initialize.body.binding_epoch", "initialized.value.config.binding_epoch"],
            "adapter-local-native-process-context",
            "nonzero-seed-and-exact-echo",
        ),
        binding_rule(
            &[
                "initialize.body.authority_epoch",
                "initialized.value.config.authority_epoch",
                "admission-frozen.value.authority_epoch",
                "closure-progress.value.authority_epoch",
                "handoff-query.value.authority_epoch",
            ],
            "adapter-local-scope-authority-context",
            "nonzero-seed-stable-before-commit-close-and-exactly-one-successor-after-first-commit-close",
        ),
        binding_rule(
            &[
                "prepare.body.binding_epoch",
                "commit.body.binding_epoch",
                "complete.body.binding_epoch",
                "acknowledge-publication.body.binding_epoch",
            ],
            "adapter-local-effect-binding",
            "exact-current-binding-stale-rejected-before-transition",
        ),
        binding_rule(
            &[
                "effect-registered.value.binding_epoch",
                "effect-prepared.value.binding_epoch",
                "effect-committed.value.binding_epoch",
                "effect-completed.value.binding_epoch",
                "publication-acknowledged.value.binding_epoch",
            ],
            "adapter-local-effect-binding",
            "exact-accepted-effect-binding",
        ),
        binding_rule(
            &[
                "effect-committed.value.result",
                "effect-committed.value.domain_revision",
                "effect-committed.value.commit_sequence",
                "effect-committed.value.registry_replay",
            ],
            "adapter-local-effect-commit-replay",
            "first-success-retained-and-new-request-id-success-requires-registry-replay-with-exact-result-domain-revision-commit-sequence-match",
        ),
        binding_rule(
            &[
                "admission-frozen.value.binding_epoch",
                "closure-progress.value.binding_epoch",
                "handoff-query.value.binding_epoch",
            ],
            "adapter-local-freeze-progress-binding-context",
            "exact-current-scope-binding",
        ),
        binding_rule(
            &["crash-service.body.binding_epoch", "service-crashed.value.previous_binding_epoch"],
            "adapter-local-pre-crash-binding-context",
            "exact-active-binding",
        ),
        binding_rule(
            &[
                "service-crashed.value.crashed_binding_epoch",
                "rebind-service.body.crashed_binding_epoch",
                "service-rebound.value.binding_epoch",
            ],
            "adapter-local-rebound-binding-context",
            "exact-next-epoch-at-crash-and-stable-through-rebind",
        ),
        binding_rule(
            &[
                "service-crashed.value.cohort[].binding_epoch",
                "service-rebound.value.adopted[].previous_binding_epoch",
            ],
            "adapter-local-pre-crash-effect-binding",
            "exact-per-effect-old-binding",
        ),
        binding_rule(
            &[
                "service-rebound.value.adopted[].binding_epoch",
                "service-rebound.value.binding_epoch",
            ],
            "adapter-local-adopted-effect-binding",
            "exact-per-effect-adopted-binding",
        ),
    ]
}

fn binding_rule(native_fields: &[&str], verified_mapping_context: &str, rule: &str) -> BindingRule {
    BindingRule {
        native_fields: strings(native_fields),
        verified_mapping_context: verified_mapping_context.into(),
        rule: rule.into(),
    }
}

fn accepted_operation_mappings() -> Vec<OperationMappingV2> {
    [
        ("initialize", "adapter-local-process-context", "evidence-only", "none"),
        ("register", "adapter-local-effect-evidence", "evidence-only", "none"),
        (
            "prepare",
            "adapter-local-effect-evidence",
            "evidence-only-current-binding-idempotent-for-active-uncommitted-selector",
            "none",
        ),
        (
            "commit",
            "adapter-local-effect-evidence",
            "evidence-only-after-native-transition-current-binding",
            "none",
        ),
        ("complete", "adapter-local-effect-evidence", "evidence-only-current-binding", "none"),
        (
            "acknowledge-publication",
            "adapter-local-effect-evidence",
            "evidence-only-current-binding",
            "none",
        ),
        (
            "crash-service",
            "adapter-local-binding-transition",
            "candidate-binding-fence-evidence-no-authority-receipt",
            "none",
        ),
        (
            "rebind-service",
            "adapter-local-binding-transition",
            "candidate-same-scope-adoption-evidence-no-authority-receipt",
            "none",
        ),
        (
            "freeze",
            "neutral-operation:effect-freeze",
            "candidate-admission-frozen-requires-neutral-manifest",
            "verified-prepare-intent",
        ),
        (
            "abort-uncommitted",
            "adapter-local-effect-evidence",
            "evidence-only-never-authority",
            "none",
        ),
        (
            "thaw",
            "neutral-operation:effect-thaw",
            "candidate-admission-thawed-requires-verified-abort",
            "verified-ownership-abort",
        ),
        (
            "close-step",
            "neutral-operation:effect-close",
            "candidate-closing-or-closed-requires-verified-commit-and-neutral-manifest",
            "verified-ownership-commit",
        ),
        ("query", "adapter-local-observation", "observation-only-never-authority", "none"),
        ("shutdown", "adapter-local-process-context", "evidence-only", "none"),
    ]
    .into_iter()
    .map(|(native, projection_target, result, ownership_input)| OperationMappingV2 {
        native: native.into(),
        projection_target: projection_target.into(),
        result: result.into(),
        ownership_input: ownership_input.into(),
    })
    .collect()
}

fn accepted_receipt_mappings() -> Vec<ReceiptMappingV2> {
    [
        ("initialized", "adapter-local-process-context", "evidence-only"),
        ("effect-registered", "adapter-local-effect-evidence", "candidate-native-effect-binding"),
        (
            "effect-prepared",
            "adapter-local-effect-evidence",
            "candidate-prepared-current-binding-idempotent-new-request-id",
        ),
        (
            "effect-committed",
            "adapter-local-effect-evidence",
            "candidate-committed-current-binding",
        ),
        (
            "effect-completed",
            "adapter-local-effect-evidence",
            "candidate-kernel-terminal-current-binding-publication-may-remain",
        ),
        (
            "publication-acknowledged",
            "adapter-local-effect-evidence",
            "candidate-publication-cleared-current-binding",
        ),
        (
            "service-crashed",
            "adapter-local-verified-context",
            "candidate-binding-advance-and-old-binding-recovery-cohort",
        ),
        (
            "service-rebound",
            "adapter-local-verified-context",
            "candidate-exact-adoption-requires-zero-recovery-remaining",
        ),
        (
            "admission-frozen",
            "neutral-receipt:nexus-freeze",
            "candidate-requires-neutral-manifest-and-context-recompute",
        ),
        ("uncommitted-aborted", "adapter-local-effect-evidence", "evidence-only-never-authority"),
        (
            "admission-thawed",
            "neutral-receipt:nexus-thaw",
            "candidate-requires-verified-ownership-abort",
        ),
        (
            "closure-progress",
            "neutral-receipt:closure-progress-or-closure",
            "candidate-requires-verified-ownership-commit-and-neutral-manifest",
        ),
        ("handoff-query", "adapter-local-observation", "observation-only-never-authority"),
        ("shutdown", "adapter-local-process-context", "evidence-only"),
    ]
    .into_iter()
    .map(|(native, projection_target, result)| ReceiptMappingV2 {
        native: native.into(),
        projection_target: projection_target.into(),
        result: result.into(),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_semantic_parser_rejects_twelve_operation_and_unknown_shapes() {
        let mut old_contract = String::from_utf8(CONTRACT_BYTES.to_vec()).unwrap();
        old_contract = remove_toml_mapping(old_contract, "operation_mapping", "crash-service");
        old_contract = remove_toml_mapping(old_contract, "operation_mapping", "rebind-service");
        assert!(parse_nexus_effect_peer_native_v1_refinement_v2(old_contract.as_bytes()).is_err());

        let mut old_freeze: serde_json::Value = serde_json::from_slice(FREEZE_BYTES).unwrap();
        old_freeze["operations"]
            .as_array_mut()
            .unwrap()
            .retain(|value| value != "crash-service" && value != "rebind-service");
        old_freeze["receipt_kinds"]
            .as_array_mut()
            .unwrap()
            .retain(|value| value != "service-crashed" && value != "service-rebound");
        assert!(
            parse_nexus_effect_peer_native_v1_freeze(&serde_json::to_vec(&old_freeze).unwrap())
                .is_err()
        );

        let freeze = String::from_utf8(FREEZE_BYTES.to_vec()).unwrap();
        let unknown = freeze
            .replace("\"protocol_major\": 1,", "\"protocol_major\": 1,\n  \"future_field\": true,");
        assert!(parse_nexus_effect_peer_native_v1_freeze(unknown.as_bytes()).is_err());
    }

    #[test]
    fn internal_semantic_parser_rejects_version_mapping_and_qualification_drift() {
        let contract = String::from_utf8(CONTRACT_BYTES.to_vec()).unwrap();
        for changed in [
            contract.replace(
                "a8c73f2f889825efa58e1fc43d9178ca06017882",
                "b8c73f2f889825efa58e1fc43d9178ca06017882",
            ),
            contract.replace(
                "29d9fff455b1697ef80959b22862668ca7e09c6bf077812362c265013daad040",
                "39d9fff455b1697ef80959b22862668ca7e09c6bf077812362c265013daad040",
            ),
            contract.replace(
                "canonical_snapshot_recomputed_by_neutral = false",
                "canonical_snapshot_recomputed_by_neutral = true",
            ),
            contract.replace("commit.body.binding_epoch", "commit.body.client_effect"),
            contract.replace(
                "candidate-binding-advance-and-old-binding-recovery-cohort",
                "candidate-binding-advance-and-frozen-cohort",
            ),
            contract.replace(
                "upstream_native_fixture_execution = false",
                "upstream_native_fixture_execution = true",
            ),
            contract.replace(
                "status = \"candidate-unqualified\"",
                "status = \"candidate-unqualified\"\nfuture_field = true",
            ),
        ] {
            assert!(parse_nexus_effect_peer_native_v1_refinement_v2(changed.as_bytes()).is_err());
        }
    }

    fn remove_toml_mapping(mut input: String, table: &str, native: &str) -> String {
        let marker = format!("\n[[{table}]]\n");
        let mut cursor = 0;
        while let Some(relative_start) = input[cursor..].find(&marker) {
            let start = cursor + relative_start;
            let body_start = start + marker.len();
            let end = input[body_start..]
                .find("\n[[")
                .map_or(input.len(), |relative_end| body_start + relative_end);
            let body = &input[body_start..end];
            if body.contains(&format!("native = \"{native}\"")) {
                input.replace_range(start..end, "");
                return input;
            }
            cursor = end;
        }
        panic!("mapping {table}/{native} not found")
    }
}
