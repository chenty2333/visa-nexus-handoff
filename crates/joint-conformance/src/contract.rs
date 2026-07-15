use serde::Deserialize;

use crate::{ACCEPTED_REGISTRY_SHA256, ConformanceError, Result, sha256};

pub const WIRE_CONTRACT_SCHEMA: &str = "visa-nexus-handoff.wire-contract.v1";
pub const REFINEMENT_MAP_SCHEMA: &str = "visa-nexus-handoff.refinement-map.v1";
pub const ACCEPTED_WIRE_CONTRACT_SHA256: &str =
    "29d9fff455b1697ef80959b22862668ca7e09c6bf077812362c265013daad040";
pub const ACCEPTED_REFINEMENT_MAP_SHA256: &str =
    "5f2136a2dcb63e836194fbbac3561d2a2b577fb28405701eb6a8e4a4048c8f80";
pub const VISA_CONCRETE_REGISTRY_SHA256: &str =
    "4bc9c66bd88659a59407e1d296d8df101c0ada14598e759c66713583501d7485";

const CLAIM_ID: &str = "bounded-joint-handoff-refinement-v1";
const VISA_ANALYZED_REVISION: &str = "01692baa8d2b42ac901c3f354753e0208728ae71";
const NEXUS_ANALYZED_REVISION: &str = "7829e609b3d770b684316a30170a7412faa62f9b";
const WIRE_CONTRACT_BYTES: &[u8] = include_bytes!("../../../specs/joint-handoff/wire-v1.toml");
const REFINEMENT_MAP_BYTES: &[u8] =
    include_bytes!("../../../specs/joint-handoff/refinement-map.toml");

const CASE_IDS: &[&str] = &[
    "freeze-wins-effect-commit",
    "effect-commit-wins-freeze",
    "destination-prepare-fails-abort-thaw",
    "commit-ack-lost-query-close",
    "frozen-service-crash-rebind",
    "unresolved-tombstone-blocks-seal",
    "stale-token-scope-epoch-probes",
    "abort-commit-race-abort-wins",
    "abort-commit-race-commit-wins",
    "source-crash-after-commit-before-close",
    "destination-crash-before-activation",
    "concurrent-two-destinations",
    "crash-after-freeze-before-seal",
    "stale-destination-prepared-receipt",
    "duplicate-reordered-receipts",
    "precommit-abort-preserves-uncommitted-effect",
];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireContract {
    pub schema: String,
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub claim_id: String,
    pub authentication_profile: String,
    pub request_identity: Vec<RequestIdentityField>,
    pub issuer_roles: Vec<IssuerRole>,
    pub issuer_identity_fixed_per_handoff: bool,
    pub previous_digest_scope: PreviousDigestScope,
    pub cross_issuer_causality: CrossIssuerCausality,
    pub operations: Vec<OperationKind>,
    pub common_prefix: Vec<OperationKind>,
    pub abort_branch: Vec<OperationKind>,
    pub commit_branch: Vec<OperationKind>,
    #[serde(rename = "receipt")]
    pub receipts: Vec<ReceiptContract>,
    #[serde(rename = "recovery_rule")]
    pub recovery_rules: Vec<RecoveryRule>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestIdentityField {
    HandoffId,
    OperationKind,
    RequestDigest,
    ExpectedStateSequence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IssuerRole {
    Ownership,
    VisaSource,
    VisaDestination,
    EffectClosure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PreviousDigestScope {
    SameIssuerIncarnationKeyLog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CrossIssuerCausality {
    TypedPayloadReferences,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OperationKind {
    OwnershipReserve,
    VisaSourceFreeze,
    RecordEffectFreezeAttempt,
    EffectFreeze,
    VisaDestinationPrepare,
    OwnershipSeal,
    OwnershipAbort,
    OwnershipCommit,
    EffectThaw,
    EffectClose,
    VisaSourceResume,
    VisaSourceFence,
    VisaDestinationActivate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReceiptKind {
    PrepareIntent,
    VisaFreeze,
    NexusFreeze,
    DestinationPrepared,
    OwnershipPrepared,
    OwnershipAbort,
    OwnershipCommit,
    NexusThaw,
    ClosureProgress,
    Closure,
    RetainedTombstone,
    VisaSourceFence,
    VisaSourceResume,
    VisaDestinationActivation,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptContract {
    pub kind: ReceiptKind,
    pub issuer_role: IssuerRole,
    pub required_causal_refs: Vec<ReceiptKind>,
    pub optional_causal_refs: Vec<ReceiptKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecoveryCondition {
    OwnershipOutcomeUnknown,
    EffectFreezeOutcomeUnknown,
    ExactOwnershipAbort,
    ExactOwnershipCommit,
    RetainedPostCommitTombstone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecoveryResult {
    RemainFrozen,
    RetainAttemptAndRemainFrozen,
    ExactEffectThawThenVisaSourceResume,
    EffectCloseThenVisaSourceFenceThenDestinationActivation,
    RecoveryRequiredUntilFreshClosure,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryRule {
    pub condition: RecoveryCondition,
    pub required_result: RecoveryResult,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefinementMap {
    pub schema: String,
    pub claim_id: String,
    pub mapping_kind: MappingKind,
    pub adapter_qualification: bool,
    pub qualification_note: String,
    pub analyzed_baselines: AnalyzedBaselines,
    pub abstract_registry: AbstractRegistryIdentity,
    pub concrete_registry: ConcreteRegistryIdentity,
    #[serde(rename = "case_mapping")]
    pub case_mappings: Vec<CaseMapping>,
    #[serde(rename = "concrete_extension")]
    pub concrete_extensions: Vec<ConcreteExtension>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MappingKind {
    CaseIdIdentityOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalyzedBaselines {
    pub visa_revision: String,
    pub nexus_revision: String,
    pub status: BaselineStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BaselineStatus {
    PreImplementationAnalysisOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbstractRegistryIdentity {
    pub identity_domain: String,
    pub schema: String,
    pub source_path: String,
    pub sha256: String,
    pub case_count: usize,
    pub normative: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConcreteRegistryIdentity {
    pub identity_domain: String,
    pub schema: String,
    pub source_path: String,
    pub sha256: String,
    pub case_count: usize,
    pub source_status: ConcreteSourceStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConcreteSourceStatus {
    ReferenceRegistrySnapshotNotAdapterQualified,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseMapping {
    pub abstract_case_id: String,
    pub concrete_case_id: String,
    pub relation: CaseRelation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaseRelation {
    CaseIdIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConcreteExtension {
    pub concrete_case_id: String,
    pub relation: ExtensionRelation,
    pub normative_to_abstract_registry: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExtensionRelation {
    PostCommitRetainedRecoveryExtension,
}

pub fn load_wire_contract() -> Result<WireContract> {
    require_canonical_digest("wire contract", WIRE_CONTRACT_BYTES, ACCEPTED_WIRE_CONTRACT_SHA256)?;
    parse_wire_contract(WIRE_CONTRACT_BYTES)
}

pub fn parse_wire_contract(bytes: &[u8]) -> Result<WireContract> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| ConformanceError::new(format!("wire contract is not UTF-8: {error}")))?;
    let contract: WireContract = toml::from_str(text)?;
    validate_wire_contract(&contract)?;
    Ok(contract)
}

pub fn load_refinement_map() -> Result<RefinementMap> {
    require_canonical_digest(
        "refinement map",
        REFINEMENT_MAP_BYTES,
        ACCEPTED_REFINEMENT_MAP_SHA256,
    )?;
    parse_refinement_map(REFINEMENT_MAP_BYTES)
}

pub fn parse_refinement_map(bytes: &[u8]) -> Result<RefinementMap> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| ConformanceError::new(format!("refinement map is not UTF-8: {error}")))?;
    let map: RefinementMap = toml::from_str(text)?;
    validate_refinement_map(&map)?;
    Ok(map)
}

pub(crate) const fn wire_contract_bytes() -> &'static [u8] {
    WIRE_CONTRACT_BYTES
}

pub(crate) const fn refinement_map_bytes() -> &'static [u8] {
    REFINEMENT_MAP_BYTES
}

fn require_canonical_digest(name: &str, bytes: &[u8], expected: &str) -> Result<()> {
    let observed = sha256(bytes);
    if observed != expected {
        return Err(ConformanceError::new(format!(
            "{name} digest drifted: expected {expected}, observed {observed}"
        )));
    }
    Ok(())
}

fn validate_wire_contract(contract: &WireContract) -> Result<()> {
    if contract.schema != WIRE_CONTRACT_SCHEMA
        || contract.protocol_major != 1
        || contract.protocol_minor != 0
        || contract.claim_id != CLAIM_ID
        || contract.authentication_profile
            != "native-pinned-verifier; stage0-checksum-not-cryptographic"
        || !contract.issuer_identity_fixed_per_handoff
        || contract.previous_digest_scope != PreviousDigestScope::SameIssuerIncarnationKeyLog
        || contract.cross_issuer_causality != CrossIssuerCausality::TypedPayloadReferences
    {
        return Err(ConformanceError::new("wire contract header or authority policy drifted"));
    }

    let expected_request_identity = [
        RequestIdentityField::HandoffId,
        RequestIdentityField::OperationKind,
        RequestIdentityField::RequestDigest,
        RequestIdentityField::ExpectedStateSequence,
    ];
    let expected_issuer_roles = [
        IssuerRole::Ownership,
        IssuerRole::VisaSource,
        IssuerRole::VisaDestination,
        IssuerRole::EffectClosure,
    ];
    let expected_operations = [
        OperationKind::OwnershipReserve,
        OperationKind::VisaSourceFreeze,
        OperationKind::RecordEffectFreezeAttempt,
        OperationKind::EffectFreeze,
        OperationKind::VisaDestinationPrepare,
        OperationKind::OwnershipSeal,
        OperationKind::OwnershipAbort,
        OperationKind::OwnershipCommit,
        OperationKind::EffectThaw,
        OperationKind::EffectClose,
        OperationKind::VisaSourceResume,
        OperationKind::VisaSourceFence,
        OperationKind::VisaDestinationActivate,
    ];
    let expected_common_prefix = &expected_operations[..6];
    let expected_abort_branch =
        [OperationKind::OwnershipAbort, OperationKind::EffectThaw, OperationKind::VisaSourceResume];
    let expected_commit_branch = [
        OperationKind::OwnershipCommit,
        OperationKind::EffectClose,
        OperationKind::VisaSourceFence,
        OperationKind::VisaDestinationActivate,
    ];
    if contract.request_identity != expected_request_identity
        || contract.issuer_roles != expected_issuer_roles
        || contract.operations != expected_operations
        || contract.common_prefix != expected_common_prefix
        || contract.abort_branch != expected_abort_branch
        || contract.commit_branch != expected_commit_branch
    {
        return Err(ConformanceError::new("wire operation or identity set drifted"));
    }

    if contract.receipts != accepted_receipts() {
        return Err(ConformanceError::new("wire receipt set or causal bindings drifted"));
    }
    if contract.recovery_rules != accepted_recovery_rules() {
        return Err(ConformanceError::new("wire recovery rule set drifted"));
    }
    Ok(())
}

fn accepted_receipts() -> Vec<ReceiptContract> {
    use IssuerRole::{EffectClosure, Ownership, VisaDestination, VisaSource};
    use ReceiptKind::{
        Closure, ClosureProgress, DestinationPrepared, NexusFreeze, NexusThaw, OwnershipAbort,
        OwnershipCommit, OwnershipPrepared, PrepareIntent, RetainedTombstone,
        VisaDestinationActivation, VisaFreeze, VisaSourceFence, VisaSourceResume,
    };

    vec![
        receipt(PrepareIntent, Ownership, &[], &[]),
        receipt(VisaFreeze, VisaSource, &[PrepareIntent], &[]),
        receipt(NexusFreeze, EffectClosure, &[PrepareIntent], &[]),
        receipt(
            DestinationPrepared,
            VisaDestination,
            &[PrepareIntent, VisaFreeze, NexusFreeze],
            &[],
        ),
        receipt(
            OwnershipPrepared,
            Ownership,
            &[PrepareIntent, VisaFreeze, NexusFreeze, DestinationPrepared],
            &[],
        ),
        receipt(OwnershipAbort, Ownership, &[PrepareIntent], &[OwnershipPrepared]),
        receipt(OwnershipCommit, Ownership, &[OwnershipPrepared], &[]),
        receipt(NexusThaw, EffectClosure, &[NexusFreeze, OwnershipAbort], &[]),
        receipt(ClosureProgress, EffectClosure, &[NexusFreeze, OwnershipCommit], &[]),
        receipt(Closure, EffectClosure, &[NexusFreeze, OwnershipCommit], &[ClosureProgress]),
        receipt(
            RetainedTombstone,
            EffectClosure,
            &[NexusFreeze, OwnershipCommit],
            &[ClosureProgress],
        ),
        receipt(VisaSourceFence, VisaSource, &[VisaFreeze, OwnershipCommit, Closure], &[]),
        receipt(VisaSourceResume, VisaSource, &[VisaFreeze, OwnershipAbort], &[NexusThaw]),
        receipt(
            VisaDestinationActivation,
            VisaDestination,
            &[DestinationPrepared, OwnershipCommit, Closure, VisaSourceFence],
            &[],
        ),
    ]
}

fn receipt(
    kind: ReceiptKind,
    issuer_role: IssuerRole,
    required_causal_refs: &[ReceiptKind],
    optional_causal_refs: &[ReceiptKind],
) -> ReceiptContract {
    ReceiptContract {
        kind,
        issuer_role,
        required_causal_refs: required_causal_refs.to_vec(),
        optional_causal_refs: optional_causal_refs.to_vec(),
    }
}

fn accepted_recovery_rules() -> Vec<RecoveryRule> {
    use RecoveryCondition::{
        EffectFreezeOutcomeUnknown, ExactOwnershipAbort, ExactOwnershipCommit,
        OwnershipOutcomeUnknown, RetainedPostCommitTombstone,
    };
    use RecoveryResult::{
        EffectCloseThenVisaSourceFenceThenDestinationActivation,
        ExactEffectThawThenVisaSourceResume, RecoveryRequiredUntilFreshClosure, RemainFrozen,
        RetainAttemptAndRemainFrozen,
    };

    vec![
        RecoveryRule { condition: OwnershipOutcomeUnknown, required_result: RemainFrozen },
        RecoveryRule {
            condition: EffectFreezeOutcomeUnknown,
            required_result: RetainAttemptAndRemainFrozen,
        },
        RecoveryRule {
            condition: ExactOwnershipAbort,
            required_result: ExactEffectThawThenVisaSourceResume,
        },
        RecoveryRule {
            condition: ExactOwnershipCommit,
            required_result: EffectCloseThenVisaSourceFenceThenDestinationActivation,
        },
        RecoveryRule {
            condition: RetainedPostCommitTombstone,
            required_result: RecoveryRequiredUntilFreshClosure,
        },
    ]
}

fn validate_refinement_map(map: &RefinementMap) -> Result<()> {
    if map.schema != REFINEMENT_MAP_SCHEMA
        || map.claim_id != CLAIM_ID
        || map.mapping_kind != MappingKind::CaseIdIdentityOnly
        || map.adapter_qualification
        || map.qualification_note
            != "This map fixes case identity and analyzed inputs only; it is not evidence that either production adapter is qualified."
    {
        return Err(ConformanceError::new(
            "refinement map header or qualification boundary drifted",
        ));
    }
    if map.analyzed_baselines.visa_revision != VISA_ANALYZED_REVISION
        || map.analyzed_baselines.nexus_revision != NEXUS_ANALYZED_REVISION
        || map.analyzed_baselines.status != BaselineStatus::PreImplementationAnalysisOnly
    {
        return Err(ConformanceError::new("refinement analyzed baselines drifted"));
    }
    if map.abstract_registry.identity_domain != "neutral-abstract-fault-registry"
        || map.abstract_registry.schema != "visa-nexus-handoff.fault-matrix.v1"
        || map.abstract_registry.source_path != "specs/joint-handoff/fault-matrix.toml"
        || map.abstract_registry.sha256 != ACCEPTED_REGISTRY_SHA256
        || map.abstract_registry.case_count != CASE_IDS.len()
        || !map.abstract_registry.normative
    {
        return Err(ConformanceError::new("abstract registry identity drifted"));
    }
    if map.concrete_registry.identity_domain != "visa-concrete-reference-registry"
        || map.concrete_registry.schema != "visa-joint-handoff-case-registry.v1"
        || map.concrete_registry.source_path
            != "crates/testing/visa-conformance/src/joint_handoff/model.rs::JOINT_HANDOFF_CASE_DEFINITIONS"
        || map.concrete_registry.sha256 != VISA_CONCRETE_REGISTRY_SHA256
        || map.concrete_registry.case_count != CASE_IDS.len()
        || map.concrete_registry.source_status
            != ConcreteSourceStatus::ReferenceRegistrySnapshotNotAdapterQualified
        || map.abstract_registry.identity_domain == map.concrete_registry.identity_domain
    {
        return Err(ConformanceError::new("concrete registry identity drifted or was conflated"));
    }
    if map.case_mappings.len() != CASE_IDS.len() {
        return Err(ConformanceError::new("refinement map case population drifted"));
    }
    for (mapping, expected_id) in map.case_mappings.iter().zip(CASE_IDS) {
        if mapping.abstract_case_id != *expected_id
            || mapping.concrete_case_id != *expected_id
            || mapping.relation != CaseRelation::CaseIdIdentity
        {
            return Err(ConformanceError::new(format!(
                "refinement case identity drifted at {expected_id}"
            )));
        }
    }
    let expected_extension = ConcreteExtension {
        concrete_case_id: "supplemental-postcommit-retained-tombstone".to_owned(),
        relation: ExtensionRelation::PostCommitRetainedRecoveryExtension,
        normative_to_abstract_registry: false,
    };
    if map.concrete_extensions != [expected_extension] {
        return Err(ConformanceError::new(
            "concrete extension set drifted or became normative to the abstract registry",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_wire_and_refinement_contracts_validate() {
        load_wire_contract().unwrap();
        load_refinement_map().unwrap();
    }

    #[test]
    fn wire_parser_rejects_unknown_fields_and_closed_set_drift() {
        let unknown = String::from_utf8(WIRE_CONTRACT_BYTES.to_vec()).unwrap().replacen(
            "schema =",
            "unexpected = true\nschema =",
            1,
        );
        assert!(parse_wire_contract(unknown.as_bytes()).is_err());

        let unknown_operation = String::from_utf8(WIRE_CONTRACT_BYTES.to_vec()).unwrap().replacen(
            "\n  \"effect-close\",",
            "\n  \"effect-erase\",",
            1,
        );
        assert!(parse_wire_contract(unknown_operation.as_bytes()).is_err());

        let missing_receipt = String::from_utf8(WIRE_CONTRACT_BYTES.to_vec())
            .unwrap()
            .replace(
                "\n[[receipt]]\nkind = \"visa-destination-activation\"\nissuer_role = \"visa-destination\"\nrequired_causal_refs = [\"destination-prepared\", \"ownership-commit\", \"closure\", \"visa-source-fence\"]\noptional_causal_refs = []\n",
                "\n",
            );
        assert!(parse_wire_contract(missing_receipt.as_bytes()).is_err());

        let missing_recovery = String::from_utf8(WIRE_CONTRACT_BYTES.to_vec())
            .unwrap()
            .replace(
                "\n[[recovery_rule]]\ncondition = \"retained-post-commit-tombstone\"\nrequired_result = \"recovery-required-until-fresh-closure\"\n",
                "\n",
            );
        assert!(parse_wire_contract(missing_recovery.as_bytes()).is_err());
    }

    #[test]
    fn refinement_parser_keeps_registry_domains_and_extension_boundary_distinct() {
        let unknown = String::from_utf8(REFINEMENT_MAP_BYTES.to_vec()).unwrap().replacen(
            "schema =",
            "verified = true\nschema =",
            1,
        );
        assert!(parse_refinement_map(unknown.as_bytes()).is_err());

        let conflated = String::from_utf8(REFINEMENT_MAP_BYTES.to_vec())
            .unwrap()
            .replace("visa-concrete-reference-registry", "neutral-abstract-fault-registry");
        assert!(parse_refinement_map(conflated.as_bytes()).is_err());

        let changed_concrete_digest = String::from_utf8(REFINEMENT_MAP_BYTES.to_vec())
            .unwrap()
            .replace(VISA_CONCRETE_REGISTRY_SHA256, ACCEPTED_REGISTRY_SHA256);
        assert!(parse_refinement_map(changed_concrete_digest.as_bytes()).is_err());

        let missing_mapping = String::from_utf8(REFINEMENT_MAP_BYTES.to_vec())
            .unwrap()
            .replace(
                "\n[[case_mapping]]\nabstract_case_id = \"duplicate-reordered-receipts\"\nconcrete_case_id = \"duplicate-reordered-receipts\"\nrelation = \"case-id-identity\"\n",
                "\n",
            );
        assert!(parse_refinement_map(missing_mapping.as_bytes()).is_err());

        let promoted_extension = String::from_utf8(REFINEMENT_MAP_BYTES.to_vec()).unwrap().replace(
            "normative_to_abstract_registry = false",
            "normative_to_abstract_registry = true",
        );
        assert!(parse_refinement_map(promoted_extension.as_bytes()).is_err());
    }
}
