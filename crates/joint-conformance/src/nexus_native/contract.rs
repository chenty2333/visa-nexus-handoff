use std::collections::BTreeMap;

use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use crate::{ConformanceError, Result, sha256};

pub const NEXUS_NATIVE_V1_REFINEMENT_SCHEMA: &str =
    "visa-nexus-handoff.nexus-native-v1-refinement.v1";
pub const ACCEPTED_NEXUS_NATIVE_V1_REFINEMENT_SHA256: &str =
    "f054fa08d48b7eed8fef18c274a464f66443410e6698474ff721bfb1a6b5cbf5";

const CLAIM_ID: &str = "bounded-joint-handoff-refinement-v1";
const CONTRACT_BYTES: &[u8] =
    include_bytes!("../../../../specs/joint-handoff/nexus-native-v1-refinement.toml");
const NEUTRAL_TO_NATIVE_DOMAIN: &[u8] =
    b"visa-nexus-handoff/nexus-native-v1/neutral-to-native/v1\0";
const NATIVE_TO_NEUTRAL_DOMAIN: &[u8] =
    b"visa-nexus-handoff/nexus-native-v1/native-to-neutral/v1\0";
const NATIVE_CONTEXT_DOMAIN: &[u8] = b"visa-nexus-handoff/nexus-native-v1/context/v1\0";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NexusNativeV1Refinement {
    pub schema: String,
    pub claim_id: String,
    pub mapping_kind: String,
    pub native_request_schema: String,
    pub native_response_schema: String,
    pub native_receipt_schema: String,
    pub neutral_wire_schema: String,
    pub native_authentication_boundary: String,
    pub adapter_qualification: bool,
    pub ownership_truth_source: bool,
    pub normative_case_count: usize,
    pub supplemental_case_count: usize,
    pub encoding: EncodingContract,
    pub raw_chain: RawChainContract,
    pub state_validation: StateValidationContract,
    pub registry_binding: RegistryBinding,
    #[serde(rename = "identity_mapping")]
    pub identity_mappings: Vec<IdentityMapping>,
    #[serde(rename = "digest_mapping")]
    pub digest_mappings: Vec<DigestMapping>,
    #[serde(rename = "context_mapping")]
    pub context_mappings: Vec<ContextMapping>,
    #[serde(rename = "readiness_mapping")]
    pub readiness_mappings: Vec<ReadinessMapping>,
    #[serde(rename = "status_mapping")]
    pub status_mappings: Vec<StatusMapping>,
    #[serde(rename = "operation_mapping")]
    pub operation_mappings: Vec<OperationMapping>,
    #[serde(rename = "unsupported")]
    pub unsupported: Vec<UnsupportedCapability>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncodingContract {
    pub transport: String,
    pub line_terminator: String,
    pub max_line_bytes: usize,
    pub canonical_json: String,
    pub integer_encoding: String,
    pub identity_projection: String,
    pub digest_projection: String,
    pub reject_zero_projection: bool,
    pub reject_projection_collision: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawChainContract {
    pub retain_request_line: bool,
    pub retain_response_line: bool,
    pub retain_error_response: bool,
    pub request_digest: String,
    pub payload_digest: String,
    pub receipt_digest: String,
    pub successful_sequence: String,
    pub parent_rule: String,
    pub exact_replay: String,
    pub request_id_conflict: String,
    pub error_advances_chain: bool,
    pub timeout_result: String,
    pub eof_result: String,
    pub malformed_result: String,
    pub query_authority: String,
    pub ownership_decision_source: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateValidationContract {
    pub decision_position: String,
    pub decision_branch: String,
    pub source_recovery_required: String,
    pub retained_latch: String,
    pub frozen_scope_revision: String,
    pub progress_context: String,
    pub progress_shape: String,
    pub cross_transcript_process_continuity: String,
    pub authority_dispositions: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryBinding {
    pub normative_case_count: usize,
    pub supplemental_case_count: usize,
    pub supplemental_case_id: String,
    pub native_v1_full_registry_qualified: bool,
    pub unsupported_normative_case_ids: Vec<String>,
    pub unsupported_supplemental_case_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityMapping {
    pub native_field: String,
    pub neutral_field: String,
    pub direction: String,
    pub domain: String,
    pub rule: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DigestMapping {
    pub native_field: String,
    pub neutral_field: String,
    pub direction: String,
    pub domain: String,
    pub rule: String,
    pub promotes_native_digest: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextMapping {
    pub native_field: String,
    pub neutral_field: String,
    pub rule: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadinessMapping {
    pub native: String,
    pub neutral: String,
    pub result: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusMapping {
    pub native: String,
    pub neutral: String,
    pub result: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationMapping {
    pub native: String,
    pub neutral: String,
    pub result: String,
    pub ownership_input: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnsupportedCapability {
    pub feature: String,
    pub case_id: String,
    pub normative: bool,
    pub native_signal: String,
    pub required_result: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProjectionDomain {
    HandoffId,
    OwnershipLogId,
    OwnershipServiceIncarnation,
    OwnershipKeyId,
    ClientEffectId,
    RegistryInstance,
    ScopeId,
    EffectIssuerIncarnation,
    NativeEffectId,
    OwnershipIntentReceiptDigest,
    NativeCohortBinding,
    NativeClassificationBinding,
    NativeTerminalManifestBinding,
}

impl ProjectionDomain {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HandoffId => "handoff-id",
            Self::OwnershipLogId => "ownership-log-id",
            Self::OwnershipServiceIncarnation => "ownership-service-incarnation",
            Self::OwnershipKeyId => "ownership-key-id",
            Self::ClientEffectId => "client-effect-id",
            Self::RegistryInstance => "registry-instance",
            Self::ScopeId => "scope-id",
            Self::EffectIssuerIncarnation => "effect-issuer-incarnation",
            Self::NativeEffectId => "native-effect-id",
            Self::OwnershipIntentReceiptDigest => "ownership-intent-receipt-digest",
            Self::NativeCohortBinding => "native-cohort-binding",
            Self::NativeClassificationBinding => "native-classification-binding",
            Self::NativeTerminalManifestBinding => "native-terminal-manifest-binding",
        }
    }

    const fn permits_neutral_to_native(self) -> bool {
        matches!(
            self,
            Self::HandoffId
                | Self::OwnershipLogId
                | Self::OwnershipServiceIncarnation
                | Self::OwnershipKeyId
                | Self::ClientEffectId
                | Self::OwnershipIntentReceiptDigest
        )
    }

    const fn permits_native_to_neutral(self) -> bool {
        matches!(
            self,
            Self::RegistryInstance
                | Self::ScopeId
                | Self::EffectIssuerIncarnation
                | Self::NativeEffectId
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeutralToNativeProjection {
    pub domain: ProjectionDomain,
    pub neutral_bytes: Vec<u8>,
    pub native_value: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeToNeutralProjection {
    pub domain: ProjectionDomain,
    pub native_value: u64,
    pub neutral_identity: [u8; 16],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeFreezeContext {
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
}

pub fn load_nexus_native_v1_refinement() -> Result<NexusNativeV1Refinement> {
    let observed = sha256(CONTRACT_BYTES);
    if observed != ACCEPTED_NEXUS_NATIVE_V1_REFINEMENT_SHA256 {
        return Err(ConformanceError::new(format!(
            "Nexus native-v1 refinement digest drifted: expected {}, observed {observed}",
            ACCEPTED_NEXUS_NATIVE_V1_REFINEMENT_SHA256
        )));
    }
    parse_nexus_native_v1_refinement(CONTRACT_BYTES)
}

pub fn parse_nexus_native_v1_refinement(bytes: &[u8]) -> Result<NexusNativeV1Refinement> {
    let text = std::str::from_utf8(bytes).map_err(|error| {
        ConformanceError::new(format!("Nexus native-v1 refinement is not UTF-8: {error}"))
    })?;
    let contract: NexusNativeV1Refinement = toml::from_str(text)?;
    validate_contract(&contract)?;
    Ok(contract)
}

pub(crate) const fn nexus_native_v1_refinement_bytes() -> &'static [u8] {
    CONTRACT_BYTES
}

pub fn project_neutral_to_native_u64(
    domain: ProjectionDomain,
    neutral_bytes: &[u8],
) -> Result<u64> {
    if !domain.permits_neutral_to_native() {
        return Err(ConformanceError::new(
            "projection domain does not permit neutral-to-native mapping",
        ));
    }
    if neutral_bytes.is_empty() {
        return Err(ConformanceError::new("neutral projection input is empty"));
    }
    let domain = domain.as_str().as_bytes();
    let domain_length = u16::try_from(domain.len())
        .map_err(|_| ConformanceError::new("projection domain is too large"))?;
    let value_length = u32::try_from(neutral_bytes.len())
        .map_err(|_| ConformanceError::new("neutral projection input is too large"))?;
    let mut digest = Sha256::new();
    digest.update(NEUTRAL_TO_NATIVE_DOMAIN);
    digest.update(domain_length.to_be_bytes());
    digest.update(domain);
    digest.update(value_length.to_be_bytes());
    digest.update(neutral_bytes);
    let output = digest.finalize();
    let value = u64::from_be_bytes(output[..8].try_into().expect("SHA-256 has eight bytes"));
    if value == 0 {
        return Err(ConformanceError::new("neutral projection produced zero"));
    }
    Ok(value)
}

pub fn project_native_u64_to_neutral_identity(
    domain: ProjectionDomain,
    native_value: u64,
) -> Result<[u8; 16]> {
    if !domain.permits_native_to_neutral() {
        return Err(ConformanceError::new(
            "projection domain does not permit native-to-neutral mapping",
        ));
    }
    if native_value == 0 {
        return Err(ConformanceError::new("native identity projection input is zero"));
    }
    let domain = domain.as_str().as_bytes();
    let domain_length = u16::try_from(domain.len())
        .map_err(|_| ConformanceError::new("projection domain is too large"))?;
    let mut digest = Sha256::new();
    digest.update(NATIVE_TO_NEUTRAL_DOMAIN);
    digest.update(domain_length.to_be_bytes());
    digest.update(domain);
    digest.update(native_value.to_be_bytes());
    let output = digest.finalize();
    let identity: [u8; 16] = output[..16].try_into().expect("SHA-256 has sixteen bytes");
    if identity == [0; 16] {
        return Err(ConformanceError::new("native identity projection produced zero"));
    }
    Ok(identity)
}

pub fn validate_neutral_to_native_projections(
    projections: &[NeutralToNativeProjection],
) -> Result<()> {
    let mut outputs = BTreeMap::<u64, (ProjectionDomain, Vec<u8>)>::new();
    for projection in projections {
        let expected = project_neutral_to_native_u64(projection.domain, &projection.neutral_bytes)?;
        if projection.native_value != expected {
            return Err(ConformanceError::new(
                "neutral-to-native projection does not match its domain and input bytes",
            ));
        }
        let input = (projection.domain, projection.neutral_bytes.clone());
        if outputs
            .insert(projection.native_value, input.clone())
            .is_some_and(|existing| existing != input)
        {
            return Err(ConformanceError::new(
                "distinct neutral projection inputs collide on one native value",
            ));
        }
    }
    Ok(())
}

pub fn validate_native_to_neutral_projections(
    projections: &[NativeToNeutralProjection],
) -> Result<()> {
    let mut outputs = BTreeMap::<[u8; 16], (ProjectionDomain, u64)>::new();
    for projection in projections {
        let expected =
            project_native_u64_to_neutral_identity(projection.domain, projection.native_value)?;
        if projection.neutral_identity != expected {
            return Err(ConformanceError::new(
                "native-to-neutral projection does not match its domain and input value",
            ));
        }
        let input = (projection.domain, projection.native_value);
        if outputs
            .insert(projection.neutral_identity, input)
            .is_some_and(|existing| existing != input)
        {
            return Err(ConformanceError::new(
                "distinct native projection inputs collide on one neutral identity",
            ));
        }
    }
    Ok(())
}

pub fn native_context_sha256(context: NativeFreezeContext) -> Result<[u8; 32]> {
    let required_nonzero = [
        context.registry_instance,
        context.boot_incarnation,
        context.scope_id,
        context.scope_generation,
        context.authority_epoch,
        context.binding_epoch,
        context.freeze_generation,
        context.cohort_digest,
        context.classification_digest,
    ];
    if required_nonzero.contains(&0) {
        return Err(ConformanceError::new(
            "native freeze context contains zero in a nonzero identity or generation field",
        ));
    }
    let values = [
        context.registry_instance,
        context.boot_incarnation,
        context.scope_id,
        context.scope_generation,
        context.authority_epoch,
        context.binding_epoch,
        context.frozen_scope_revision,
        context.freeze_generation,
        context.cohort_digest,
        context.classification_digest,
    ];
    let mut digest = Sha256::new();
    digest.update(NATIVE_CONTEXT_DOMAIN);
    for value in values {
        digest.update(value.to_be_bytes());
    }
    Ok(digest.finalize().into())
}

fn validate_contract(contract: &NexusNativeV1Refinement) -> Result<()> {
    if contract.schema != NEXUS_NATIVE_V1_REFINEMENT_SCHEMA
        || contract.claim_id != CLAIM_ID
        || contract.mapping_kind != "field-level-deterministic-projection"
        || contract.native_request_schema != "nexus.effect-peer.request.v1"
        || contract.native_response_schema != "nexus.effect-peer.response.v1"
        || contract.native_receipt_schema != "nexus.effect-peer.native-receipt.v1"
        || contract.neutral_wire_schema != "visa-nexus-handoff.wire-contract.v1"
        || contract.native_authentication_boundary != "sha256-integrity-only-not-authenticity"
        || contract.adapter_qualification
        || contract.ownership_truth_source
        || contract.normative_case_count != 16
        || contract.supplemental_case_count != 1
    {
        return Err(ConformanceError::new(
            "Nexus native-v1 refinement header or claim boundary drifted",
        ));
    }
    if contract.encoding != accepted_encoding()
        || contract.raw_chain != accepted_raw_chain()
        || contract.state_validation != accepted_state_validation()
        || contract.registry_binding != accepted_registry_binding()
    {
        return Err(ConformanceError::new(
            "Nexus native-v1 encoding, chain, or registry binding drifted",
        ));
    }
    if contract.identity_mappings != accepted_identity_mappings()
        || contract.digest_mappings != accepted_digest_mappings()
        || contract.context_mappings != accepted_context_mappings()
        || contract.readiness_mappings != accepted_readiness_mappings()
        || contract.status_mappings != accepted_status_mappings()
        || contract.operation_mappings != accepted_operation_mappings()
        || contract.unsupported != accepted_unsupported()
    {
        return Err(ConformanceError::new(
            "Nexus native-v1 field mapping or fail-closed capability set drifted",
        ));
    }
    Ok(())
}

fn accepted_encoding() -> EncodingContract {
    EncodingContract {
        transport: "bounded-json-lines".into(),
        line_terminator: "lf".into(),
        max_line_bytes: 65_536,
        canonical_json: "serde-struct-field-order-compact".into(),
        integer_encoding: "unsigned-big-endian".into(),
        identity_projection: "sha256-domain-first-16".into(),
        digest_projection: "sha256-domain-first-8".into(),
        reject_zero_projection: true,
        reject_projection_collision: true,
    }
}

fn accepted_raw_chain() -> RawChainContract {
    RawChainContract {
        retain_request_line: true,
        retain_response_line: true,
        retain_error_response: true,
        request_digest: "sha256-canonical-request".into(),
        payload_digest: "sha256-canonical-tagged-payload".into(),
        receipt_digest: "sha256-canonical-receipt-input".into(),
        successful_sequence: "contiguous-from-one".into(),
        parent_rule: "previous-successful-native-receipt".into(),
        exact_replay: "same-request-id-and-canonical-bytes-requires-byte-identical-response".into(),
        request_id_conflict: "different-canonical-bytes-rejected-without-transition".into(),
        error_advances_chain: false,
        timeout_result: "outcome-unknown-remain-frozen".into(),
        eof_result: "outcome-unknown-remain-frozen".into(),
        malformed_result: "reject-no-neutral-receipt".into(),
        query_authority: "observation-only".into(),
        ownership_decision_source: "externally-verified-typed-receipt-only".into(),
    }
}

fn accepted_state_validation() -> StateValidationContract {
    StateValidationContract {
        decision_position: "strictly-after-frozen-intent-position".into(),
        decision_branch: "thaw-xor-close".into(),
        source_recovery_required: "unsupported-rebind-no-neutral-thaw".into(),
        retained_latch: "no-later-neutral-closure-under-native-v1".into(),
        frozen_scope_revision: "u64-zero-valid-for-new-empty-scope".into(),
        progress_context: "binding-exact-authority-status-derived-scope-revision-monotonic".into(),
        progress_shape: "status-specific-strict".into(),
        cross_transcript_process_continuity:
            "not-provable-from-native-v1-wire-requires-external-pin".into(),
        authority_dispositions: "candidates-only-require-external-neutral-evidence".into(),
    }
}

fn accepted_registry_binding() -> RegistryBinding {
    RegistryBinding {
        normative_case_count: 16,
        supplemental_case_count: 1,
        supplemental_case_id: "supplemental-postcommit-retained-tombstone".into(),
        native_v1_full_registry_qualified: false,
        unsupported_normative_case_ids: vec!["frozen-service-crash-rebind".into()],
        unsupported_supplemental_case_ids: vec![
            "supplemental-postcommit-retained-tombstone".into(),
        ],
    }
}

fn accepted_identity_mappings() -> Vec<IdentityMapping> {
    vec![
        identity(
            "freeze.body.handoff_id",
            "JointHandoffKey.handoff",
            "neutral-to-native-u64",
            "handoff-id",
            "sha256-domain-first-8",
        ),
        identity(
            "thaw|close-step.body.handoff_id",
            "JointHandoffKey.handoff",
            "neutral-to-native-u64",
            "handoff-id",
            "sha256-domain-first-8",
        ),
        identity(
            "freeze.body.log_identity",
            "PrepareIntentReceipt.header.log_id",
            "neutral-to-native-u64",
            "ownership-log-id",
            "sha256-domain-first-8",
        ),
        identity(
            "thaw|close-step.body.log_identity",
            "PrepareIntentReceipt.header.log_id",
            "neutral-to-native-u64",
            "ownership-log-id",
            "sha256-domain-first-8",
        ),
        identity(
            "freeze.body.service_incarnation",
            "PrepareIntentReceipt.header.issuer_incarnation",
            "neutral-to-native-u64",
            "ownership-service-incarnation",
            "sha256-domain-first-8",
        ),
        identity(
            "thaw|close-step.body.service_incarnation",
            "PrepareIntentReceipt.header.issuer_incarnation",
            "neutral-to-native-u64",
            "ownership-service-incarnation",
            "sha256-domain-first-8",
        ),
        identity(
            "freeze.body.key_identity",
            "PrepareIntentReceipt.header.key_id",
            "neutral-to-native-u64",
            "ownership-key-id",
            "sha256-domain-first-8",
        ),
        identity(
            "thaw|close-step.body.key_identity",
            "PrepareIntentReceipt.header.key_id",
            "neutral-to-native-u64",
            "ownership-key-id",
            "sha256-domain-first-8",
        ),
        identity(
            "register.body.client_effect",
            "JointEffectRecord.effect",
            "neutral-to-native-u64",
            "client-effect-id",
            "sha256-domain-first-8",
        ),
        identity(
            "admission-frozen.registry_instance",
            "EffectScopeVersion.registry_instance",
            "native-u64-to-neutral-identity128",
            "registry-instance",
            "sha256-domain-first-16",
        ),
        identity(
            "admission-frozen.scope_id",
            "EffectScopeVersion.scope_id",
            "native-u64-to-neutral-identity128",
            "scope-id",
            "sha256-domain-first-16",
        ),
        identity(
            "admission-frozen.boot_incarnation",
            "ReceiptHeader.issuer_incarnation",
            "native-u64-to-neutral-identity128",
            "effect-issuer-incarnation",
            "sha256-domain-first-16",
        ),
        identity(
            "effect-registered.native_effect_id",
            "JointMappingManifest.native_effect_identity",
            "native-u64-to-neutral-identity128",
            "native-effect-id",
            "sha256-domain-first-16",
        ),
    ]
}

fn identity(
    native_field: &str,
    neutral_field: &str,
    direction: &str,
    domain: &str,
    rule: &str,
) -> IdentityMapping {
    IdentityMapping {
        native_field: native_field.into(),
        neutral_field: neutral_field.into(),
        direction: direction.into(),
        domain: domain.into(),
        rule: rule.into(),
    }
}

fn accepted_digest_mappings() -> Vec<DigestMapping> {
    vec![
        digest(
            "freeze.body.request_digest",
            "PrepareIntentReceipt.receipt_ref.digest",
            "neutral-to-native-u64",
            "ownership-intent-receipt-digest",
            "sha256-domain-first-8",
        ),
        digest(
            "thaw|close-step.body.request_digest",
            "PrepareIntentReceipt.receipt_ref.digest",
            "neutral-to-native-u64",
            "ownership-intent-receipt-digest",
            "sha256-domain-first-8",
        ),
        digest(
            "admission-frozen.cohort_digest",
            "NexusFreezeReceipt.effect_cohort_digest",
            "native-binding-plus-neutral-recompute",
            "native-cohort-binding",
            "retain-u64-and-recompute-sha256-from-neutral-effect-manifest",
        ),
        digest(
            "admission-frozen.classification_digest",
            "NexusFreezeReceipt.classification_root",
            "native-binding-plus-neutral-recompute",
            "native-classification-binding",
            "retain-u64-and-recompute-sha256-from-neutral-effect-manifest",
        ),
        digest(
            "closure-progress.terminal_manifest_digest",
            "ClosureReceipt.effect_manifest_digest",
            "native-binding-plus-neutral-recompute",
            "native-terminal-manifest-binding",
            "retain-u64-and-recompute-sha256-from-frozen-neutral-effect-manifest",
        ),
    ]
}

fn digest(
    native_field: &str,
    neutral_field: &str,
    direction: &str,
    domain: &str,
    rule: &str,
) -> DigestMapping {
    DigestMapping {
        native_field: native_field.into(),
        neutral_field: neutral_field.into(),
        direction: direction.into(),
        domain: domain.into(),
        rule: rule.into(),
        promotes_native_digest: false,
    }
}

fn accepted_context_mappings() -> Vec<ContextMapping> {
    [
        (
            "admission-frozen.registry_instance",
            "NexusFreezeReceipt.registry_instance",
            "identity-projection",
        ),
        ("admission-frozen.scope_id", "NexusFreezeReceipt.scope_id", "identity-projection"),
        ("admission-frozen.scope_generation", "NexusFreezeReceipt.scope_generation", "exact-u64"),
        ("admission-frozen.authority_epoch", "NexusFreezeReceipt.authority_epoch", "exact-u64"),
        ("admission-frozen.freeze_generation", "NexusFreezeReceipt.freeze_generation", "exact-u64"),
        ("freeze.body.intent_position", "PrepareIntentReceipt.header.sequence", "exact-u64"),
        (
            "thaw|close-step.body.decision_position",
            "OwnershipAbortReceipt|OwnershipCommitReceipt.header.sequence",
            "exact-u64-from-externally-verified-receipt",
        ),
        (
            "admission-frozen.boot_incarnation",
            "JointMappingManifest.native_context",
            "sha256-context-member",
        ),
        (
            "admission-frozen.binding_epoch",
            "JointMappingManifest.native_context",
            "sha256-context-member",
        ),
        (
            "admission-frozen.frozen_scope_revision",
            "JointMappingManifest.native_context",
            "sha256-context-member",
        ),
        (
            "admission-frozen.cohort_digest",
            "JointMappingManifest.native_context",
            "sha256-context-member",
        ),
        (
            "admission-frozen.classification_digest",
            "JointMappingManifest.native_context",
            "sha256-context-member",
        ),
    ]
    .into_iter()
    .map(|(native_field, neutral_field, rule)| ContextMapping {
        native_field: native_field.into(),
        neutral_field: neutral_field.into(),
        rule: rule.into(),
    })
    .collect()
}

fn accepted_readiness_mappings() -> Vec<ReadinessMapping> {
    [
        (
            "ready-to-commit",
            "ready-to-commit",
            "candidate-nexus-freeze-ready-requires-neutral-manifest",
        ),
        ("needs-abort", "blocked", "emit-nexus-freeze-blocked"),
        ("publication-pending", "blocked", "emit-nexus-freeze-blocked"),
        ("blocked-retained", "blocked", "emit-nexus-freeze-blocked"),
    ]
    .into_iter()
    .map(|(native, neutral, result)| ReadinessMapping {
        native: native.into(),
        neutral: neutral.into(),
        result: result.into(),
    })
    .collect()
}

fn accepted_status_mappings() -> Vec<StatusMapping> {
    [
        ("frozen", "prepared-frozen-observation", "observation-only-no-neutral-receipt"),
        ("aborted", "abort-observation", "observation-only-no-neutral-receipt"),
        (
            "closing",
            "source-close-pending",
            "candidate-closure-progress-requires-verified-commit-and-neutral-manifest",
        ),
        ("retained", "destination-recovery-required", "unsupported-retained-no-neutral-receipt"),
        (
            "closed",
            "source-closed",
            "candidate-closure-requires-verified-commit-and-neutral-terminal-manifest",
        ),
    ]
    .into_iter()
    .map(|(native, neutral, result)| StatusMapping {
        native: native.into(),
        neutral: neutral.into(),
        result: result.into(),
    })
    .collect()
}

fn accepted_operation_mappings() -> Vec<OperationMapping> {
    [
        ("initialize", "process-context", "evidence-only", "none"),
        ("register", "effect-publication-input", "evidence-only", "none"),
        ("prepare", "effect-publication-input", "evidence-only", "none"),
        ("commit", "effect-publication-input", "evidence-only-after-native-transition", "none"),
        ("complete", "effect-publication-input", "evidence-only", "none"),
        ("acknowledge-publication", "effect-publication-input", "evidence-only", "none"),
        (
            "freeze",
            "effect-freeze",
            "candidate-admission-frozen-requires-neutral-manifest",
            "verified-prepare-intent",
        ),
        ("abort-uncommitted", "effect-abort-progress", "evidence-only-never-authority", "none"),
        (
            "thaw",
            "effect-thaw",
            "candidate-admission-thawed-requires-verified-abort",
            "verified-ownership-abort",
        ),
        (
            "close-step",
            "effect-close",
            "candidate-closing-or-closed-requires-verified-commit-and-neutral-manifest",
            "verified-ownership-commit",
        ),
        ("query", "effect-query", "observation-only-never-authority", "none"),
        ("shutdown", "process-lifecycle", "evidence-only", "none"),
    ]
    .into_iter()
    .map(|(native, neutral, result, ownership_input)| OperationMapping {
        native: native.into(),
        neutral: neutral.into(),
        result: result.into(),
        ownership_input: ownership_input.into(),
    })
    .collect()
}

fn accepted_unsupported() -> Vec<UnsupportedCapability> {
    vec![
        unsupported(
            "service-rebind",
            "frozen-service-crash-rebind",
            true,
            "admission-thawed.source-recovery-required=true-and-no-native-v1-command",
            "adapter-not-qualified-remain-frozen",
        ),
        unsupported(
            "peer-process-replacement",
            "frozen-service-crash-rebind",
            true,
            "cross-transcript-process-lifetime-not-provable-from-native-v1-wire",
            "external-pin-required-otherwise-outcome-unknown-remain-frozen-new-handoff-required",
        ),
        unsupported(
            "postcommit-retained-tombstone-recovery",
            "supplemental-postcommit-retained-tombstone",
            false,
            "handoff-status-retained",
            "destination-inactive-recovery-required-no-neutral-receipt",
        ),
    ]
}

fn unsupported(
    feature: &str,
    case_id: &str,
    normative: bool,
    native_signal: &str,
    required_result: &str,
) -> UnsupportedCapability {
    UnsupportedCapability {
        feature: feature.into(),
        case_id: case_id.into(),
        normative,
        native_signal: native_signal.into(),
        required_result: required_result.into(),
    }
}
