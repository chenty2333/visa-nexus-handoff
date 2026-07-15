use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write as _,
    path::{Component, Path},
    process::Command,
};

use serde::{Deserialize, Serialize};

use crate::{
    ACCEPTED_REGISTRY_SHA256, ConformanceError, Result,
    contract::{refinement_map_bytes, wire_contract_bytes},
    execute_all_cases, is_sha256, load_nexus_native_v1_refinement, load_refinement_map,
    load_registry, load_wire_contract, nexus_native_v1_refinement_bytes,
    parse_nexus_native_v1_refinement, parse_refinement_map, parse_wire_contract,
    registry::registry_bytes,
    run_mutation_suite, sha256,
    trace::{CaseTrace, MUTATION_SCHEMA, MutationReport, verify_mutation_report},
    verify_case_trace,
};

const EVIDENCE_SCHEMA: &str = "visa-nexus-handoff.evidence.v1";
const CLAIM_ID: &str = "bounded-joint-handoff-refinement-v1";
const EVIDENCE_FILE: &str = "evidence.json";
const CHECKSUM_FILE: &str = "SHA256SUMS";
const INCOMPLETE_FILE: &str = "bundle-incomplete";
const INCOMPLETE_CONTENT: &[u8] = b"joint handoff evidence publication incomplete\n";
const MAX_ARTIFACT_BYTES: u64 = 16 * 1024 * 1024;
const TLA_JAR_SHA256: &str = "33de7da9ce1b7fffb9d1c184021178dbb051747be48504e65c584c423721a32e";
const TLA_VERSION: &str = "TLC2 Version 2026.07.09.134028 (rev: 227f61b)";

const FIXED_INPUT_BYTES: &[(&str, &[u8])] = &[
    ("inputs/upstreams.lock.toml", include_bytes!("../../../upstreams.lock.toml")),
    ("inputs/fault-matrix.toml", include_bytes!("../../../specs/joint-handoff/fault-matrix.toml")),
    (
        "inputs/joint-handoff-wire-v1.md",
        include_bytes!("../../../specs/joint-handoff/joint-handoff-wire-v1.md"),
    ),
    ("inputs/wire-v1.toml", wire_contract_bytes()),
    ("inputs/refinement-map.toml", refinement_map_bytes()),
    ("inputs/nexus-native-v1-refinement.toml", nexus_native_v1_refinement_bytes()),
    (
        "inputs/nexus-native-v1-refinement.md",
        include_bytes!("../../../specs/joint-handoff/nexus-native-v1-refinement.md"),
    ),
    ("formal/JointHandoff.tla", include_bytes!("../../../specs/joint-handoff/JointHandoff.tla")),
    (
        "formal/JointHandoffSafetyMC.cfg",
        include_bytes!("../../../specs/joint-handoff/JointHandoffSafetyMC.cfg"),
    ),
    (
        "formal/JointHandoffProgressMC.cfg",
        include_bytes!("../../../specs/joint-handoff/JointHandoffProgressMC.cfg"),
    ),
    (
        "formal/JointHandoffRollbackCounterexampleMC.cfg",
        include_bytes!("../../../specs/joint-handoff/JointHandoffRollbackCounterexampleMC.cfg"),
    ),
    (
        "toolchain/PROVENANCE.json",
        include_bytes!("../../../third_party/tlaplus/1.8.0-227f61b/PROVENANCE.json"),
    ),
    (
        "toolchain/SHA256SUMS.upstream",
        include_bytes!("../../../third_party/tlaplus/1.8.0-227f61b/SHA256SUMS"),
    ),
    (
        "toolchain/LICENSE.upstream",
        include_bytes!("../../../third_party/tlaplus/1.8.0-227f61b/LICENSE.upstream"),
    ),
    (
        "toolchain/NEUTRAL-IMPORT.json",
        include_bytes!("../../../third_party/tlaplus/1.8.0-227f61b/NEUTRAL-IMPORT.json"),
    ),
];

const REPOSITORY_INPUTS: &[(&str, &str)] = &[
    ("upstreams.lock.toml", "inputs/upstreams.lock.toml"),
    ("specs/joint-handoff/fault-matrix.toml", "inputs/fault-matrix.toml"),
    ("specs/joint-handoff/joint-handoff-wire-v1.md", "inputs/joint-handoff-wire-v1.md"),
    ("specs/joint-handoff/wire-v1.toml", "inputs/wire-v1.toml"),
    ("specs/joint-handoff/refinement-map.toml", "inputs/refinement-map.toml"),
    (
        "specs/joint-handoff/nexus-native-v1-refinement.toml",
        "inputs/nexus-native-v1-refinement.toml",
    ),
    ("specs/joint-handoff/nexus-native-v1-refinement.md", "inputs/nexus-native-v1-refinement.md"),
    ("specs/joint-handoff/JointHandoff.tla", "formal/JointHandoff.tla"),
    ("specs/joint-handoff/JointHandoffSafetyMC.cfg", "formal/JointHandoffSafetyMC.cfg"),
    ("specs/joint-handoff/JointHandoffProgressMC.cfg", "formal/JointHandoffProgressMC.cfg"),
    (
        "specs/joint-handoff/JointHandoffRollbackCounterexampleMC.cfg",
        "formal/JointHandoffRollbackCounterexampleMC.cfg",
    ),
    ("third_party/tlaplus/1.8.0-227f61b/tla2tools-227f61b.jar", "toolchain/tla2tools-227f61b.jar"),
    ("third_party/tlaplus/1.8.0-227f61b/PROVENANCE.json", "toolchain/PROVENANCE.json"),
    ("third_party/tlaplus/1.8.0-227f61b/SHA256SUMS", "toolchain/SHA256SUMS.upstream"),
    ("third_party/tlaplus/1.8.0-227f61b/LICENSE.upstream", "toolchain/LICENSE.upstream"),
    ("third_party/tlaplus/1.8.0-227f61b/NEUTRAL-IMPORT.json", "toolchain/NEUTRAL-IMPORT.json"),
];

const FORMAL_LOGS: &[(&str, &str)] = &[
    ("safety.log", "formal/safety.log"),
    ("progress.log", "formal/progress.log"),
    ("rollback-counterexample.log", "formal/rollback-counterexample.log"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicationMode {
    Staged,
    Published,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EvidenceManifest {
    schema: String,
    claim_id: String,
    bundle_id: String,
    registry_sha256: String,
    source: SourceIdentity,
    scope: ClaimScope,
    cases: Vec<CaseArtifact>,
    artifacts: Vec<ArtifactReference>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIdentity {
    revision: String,
    worktree_clean: bool,
    exact_sha_qualified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimScope {
    abstract_protocol: bool,
    production_visa_adapter: bool,
    production_nexus_adapter: bool,
    cross_host_execution: bool,
    host_reboot_recovery: bool,
    cryptographic_receipts: bool,
    rollback_protection_implemented: bool,
    tee_or_kms: bool,
    non_equivocating_ownership_log_assumed: bool,
    fail_closed_freeze_marker_assumed: bool,
}

impl ClaimScope {
    fn accepted() -> Self {
        Self {
            abstract_protocol: true,
            production_visa_adapter: false,
            production_nexus_adapter: false,
            cross_host_execution: false,
            host_reboot_recovery: false,
            cryptographic_receipts: false,
            rollback_protection_implemented: false,
            tee_or_kms: false,
            non_equivocating_ownership_log_assumed: true,
            fail_closed_freeze_marker_assumed: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseArtifact {
    case_id: String,
    trace: ArtifactReference,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtifactReference {
    uri: String,
    sha256: String,
    size: u64,
}

pub fn publish_bundle(
    repository_root: &Path,
    artifact_root: &Path,
    formal_log_root: &Path,
) -> Result<()> {
    load_wire_contract()?;
    load_refinement_map()?;
    load_nexus_native_v1_refinement()?;
    prepare_empty_root(artifact_root)?;
    write_new(artifact_root, INCOMPLETE_FILE, INCOMPLETE_CONTENT)?;

    let mut artifacts = Vec::new();
    for (source, destination) in REPOSITORY_INPUTS {
        let bytes = read_source(&repository_root.join(source), source)?;
        artifacts.push(write_artifact(artifact_root, destination, &bytes)?);
    }
    for (source, destination) in FORMAL_LOGS {
        let bytes = read_source(&formal_log_root.join(source), source)?;
        artifacts.push(write_artifact(artifact_root, destination, &bytes)?);
    }

    let registry = load_registry()?;
    let traces = execute_all_cases(&registry)?;
    let mut cases = Vec::with_capacity(traces.len());
    for trace in &traces {
        let uri = format!("cases/{}/trace.json", trace.case_id);
        let bytes = serde_json::to_vec_pretty(trace)?;
        let reference = write_artifact(artifact_root, &uri, &bytes)?;
        cases.push(CaseArtifact { case_id: trace.case_id.clone(), trace: reference.clone() });
        artifacts.push(reference);
    }
    let mutation_report = run_mutation_suite(&registry)?;
    let mutation_bytes = serde_json::to_vec_pretty(&mutation_report)?;
    artifacts.push(write_artifact(artifact_root, "mutation-report.json", &mutation_bytes)?);

    artifacts.sort_by(|left, right| left.uri.cmp(&right.uri));
    let manifest = EvidenceManifest {
        schema: EVIDENCE_SCHEMA.to_owned(),
        claim_id: CLAIM_ID.to_owned(),
        bundle_id: compute_bundle_id(&artifacts)?,
        registry_sha256: ACCEPTED_REGISTRY_SHA256.to_owned(),
        source: source_identity(repository_root),
        scope: ClaimScope::accepted(),
        cases,
        artifacts,
    };
    write_new(artifact_root, EVIDENCE_FILE, &serde_json::to_vec_pretty(&manifest)?)?;
    write_checksums(artifact_root, &manifest)?;

    verify_bundle(artifact_root, PublicationMode::Staged)?;
    fs::remove_file(artifact_root.join(INCOMPLETE_FILE))?;
    sync_directory(artifact_root)?;
    verify_bundle(artifact_root, PublicationMode::Published)
}

pub fn verify_bundle(artifact_root: &Path, mode: PublicationMode) -> Result<()> {
    let metadata = fs::symlink_metadata(artifact_root).map_err(|error| {
        ConformanceError::new(format!("cannot inspect {}: {error}", artifact_root.display()))
    })?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(ConformanceError::new(format!(
            "artifact root is not a real directory: {}",
            artifact_root.display()
        )));
    }
    validate_marker(artifact_root, mode)?;

    let manifest_bytes = read_regular(artifact_root, EVIDENCE_FILE)?;
    let manifest: EvidenceManifest = serde_json::from_slice(&manifest_bytes)?;
    validate_manifest(&manifest)?;

    let registry = load_registry()?;
    let mut referenced = BTreeSet::new();
    let mut artifact_bytes = BTreeMap::new();
    for reference in &manifest.artifacts {
        validate_reference(reference)?;
        if !referenced.insert(reference.uri.as_str()) {
            return Err(ConformanceError::new(format!("duplicate artifact URI {}", reference.uri)));
        }
        let bytes = read_regular(artifact_root, &reference.uri)?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) != reference.size
            || sha256(&bytes) != reference.sha256
        {
            return Err(ConformanceError::new(format!(
                "artifact digest or size mismatch: {}",
                reference.uri
            )));
        }
        artifact_bytes.insert(reference.uri.as_str(), bytes);
    }
    validate_expected_artifact_population(&manifest, &registry, &artifact_bytes)?;

    for (definition, case) in registry.cases.iter().zip(&manifest.cases) {
        let bytes = artifact_bytes
            .get(case.trace.uri.as_str())
            .ok_or_else(|| ConformanceError::new("case trace is not manifest-bound"))?;
        let trace: CaseTrace = serde_json::from_slice(bytes)?;
        verify_case_trace(definition, &trace)?;
    }
    let report_bytes = artifact_bytes
        .get("mutation-report.json")
        .ok_or_else(|| ConformanceError::new("mutation report is missing"))?;
    let report: MutationReport = serde_json::from_slice(report_bytes)?;
    if report.schema != MUTATION_SCHEMA {
        return Err(ConformanceError::new("mutation report schema mismatch"));
    }
    verify_mutation_report(&registry, &report)?;

    validate_formal_logs(&artifact_bytes)?;
    validate_checksum_index(artifact_root, &manifest, &manifest_bytes)?;
    validate_exact_file_set(artifact_root, &manifest, mode)
}

fn validate_manifest(manifest: &EvidenceManifest) -> Result<()> {
    if manifest.schema != EVIDENCE_SCHEMA
        || manifest.claim_id != CLAIM_ID
        || manifest.registry_sha256 != ACCEPTED_REGISTRY_SHA256
        || manifest.bundle_id != compute_bundle_id(&manifest.artifacts)?
        || manifest.scope != ClaimScope::accepted()
    {
        return Err(ConformanceError::new("evidence manifest header or claim scope drifted"));
    }
    if manifest.source.revision.is_empty()
        || manifest.source.exact_sha_qualified
            != (manifest.source.worktree_clean
                && manifest.source.revision.len() == 40
                && manifest
                    .source
                    .revision
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()))
    {
        return Err(ConformanceError::new("evidence source identity is inconsistent"));
    }
    Ok(())
}

fn compute_bundle_id(artifacts: &[ArtifactReference]) -> Result<String> {
    let fingerprint = serde_json::to_vec(&(
        ACCEPTED_REGISTRY_SHA256,
        artifacts
            .iter()
            .map(|artifact| (&artifact.uri, &artifact.sha256, artifact.size))
            .collect::<Vec<_>>(),
    ))?;
    Ok(format!("joint-handoff-{}", &sha256(&fingerprint)[..24]))
}

fn validate_expected_artifact_population(
    manifest: &EvidenceManifest,
    registry: &crate::FaultRegistry,
    artifacts: &BTreeMap<&str, Vec<u8>>,
) -> Result<()> {
    if manifest.cases.len() != registry.cases.len() {
        return Err(ConformanceError::new("manifest case population differs from registry"));
    }
    for (definition, case) in registry.cases.iter().zip(&manifest.cases) {
        let expected_uri = format!("cases/{}/trace.json", definition.id);
        if case.case_id != definition.id || case.trace.uri != expected_uri {
            return Err(ConformanceError::new(format!(
                "case artifact order differs at {}",
                definition.id
            )));
        }
    }
    let expected = expected_artifact_paths(registry);
    let actual =
        manifest.artifacts.iter().map(|artifact| artifact.uri.clone()).collect::<BTreeSet<_>>();
    if expected != actual {
        return Err(ConformanceError::new(format!(
            "manifest artifact population differs: expected={expected:?} actual={actual:?}"
        )));
    }
    if artifacts
        .get("inputs/fault-matrix.toml")
        .is_none_or(|bytes| bytes.as_slice() != registry_bytes())
    {
        return Err(ConformanceError::new("bundled fault registry differs from accepted bytes"));
    }
    let wire_contract = artifacts
        .get("inputs/wire-v1.toml")
        .ok_or_else(|| ConformanceError::new("bundled wire contract is missing"))?;
    parse_wire_contract(wire_contract)?;
    let refinement_map = artifacts
        .get("inputs/refinement-map.toml")
        .ok_or_else(|| ConformanceError::new("bundled refinement map is missing"))?;
    parse_refinement_map(refinement_map)?;
    let nexus_native_refinement = artifacts
        .get("inputs/nexus-native-v1-refinement.toml")
        .ok_or_else(|| ConformanceError::new("bundled Nexus native-v1 refinement is missing"))?;
    parse_nexus_native_v1_refinement(nexus_native_refinement)?;
    if artifacts
        .get("toolchain/tla2tools-227f61b.jar")
        .is_none_or(|bytes| sha256(bytes) != TLA_JAR_SHA256)
    {
        return Err(ConformanceError::new("bundled TLA+ tool JAR differs from the pinned bytes"));
    }
    for (uri, expected) in FIXED_INPUT_BYTES {
        if artifacts.get(uri).is_none_or(|bytes| bytes.as_slice() != *expected) {
            return Err(ConformanceError::new(format!(
                "bundled normative input differs from verifier source: {uri}"
            )));
        }
    }
    Ok(())
}

fn expected_artifact_paths(registry: &crate::FaultRegistry) -> BTreeSet<String> {
    REPOSITORY_INPUTS
        .iter()
        .map(|(_, destination)| (*destination).to_owned())
        .chain(FORMAL_LOGS.iter().map(|(_, destination)| (*destination).to_owned()))
        .chain(registry.cases.iter().map(|case| format!("cases/{}/trace.json", case.id)))
        .chain(std::iter::once("mutation-report.json".to_owned()))
        .collect()
}

fn validate_formal_logs(artifacts: &BTreeMap<&str, Vec<u8>>) -> Result<()> {
    let safety = text_artifact(artifacts, "formal/safety.log")?;
    let progress = text_artifact(artifacts, "formal/progress.log")?;
    let rollback = text_artifact(artifacts, "formal/rollback-counterexample.log")?;
    for (name, log) in [("safety", safety), ("progress", progress)] {
        if !log.contains(TLA_VERSION)
            || !log.contains("Model checking completed. No error has been found.")
            || !log.contains(&format!("FORMAL_RESULT PASS {name}"))
        {
            return Err(ConformanceError::new(format!(
                "{name} TLC log lacks the accepted completion markers"
            )));
        }
    }
    if !rollback.contains(TLA_VERSION)
        || !rollback.contains("Invariant NoForkedAuthorityHistory is violated")
        || !rollback.contains("FORMAL_RESULT PASS rollback-counterexample")
    {
        return Err(ConformanceError::new(
            "rollback TLC log lacks the exact expected counterexample markers",
        ));
    }
    Ok(())
}

fn text_artifact<'a>(artifacts: &'a BTreeMap<&str, Vec<u8>>, uri: &str) -> Result<&'a str> {
    let bytes = artifacts
        .get(uri)
        .ok_or_else(|| ConformanceError::new(format!("missing formal log {uri}")))?;
    std::str::from_utf8(bytes)
        .map_err(|error| ConformanceError::new(format!("{uri} is not UTF-8: {error}")))
}

fn write_checksums(root: &Path, manifest: &EvidenceManifest) -> Result<()> {
    let mut entries = BTreeMap::new();
    let manifest_bytes = read_regular(root, EVIDENCE_FILE)?;
    entries.insert(EVIDENCE_FILE.to_owned(), sha256(&manifest_bytes));
    for artifact in &manifest.artifacts {
        entries.insert(artifact.uri.clone(), artifact.sha256.clone());
    }
    let mut output = String::new();
    for (uri, digest) in entries {
        output.push_str(&digest);
        output.push_str("  ");
        output.push_str(&uri);
        output.push('\n');
    }
    write_new(root, CHECKSUM_FILE, output.as_bytes())
}

fn validate_checksum_index(
    root: &Path,
    manifest: &EvidenceManifest,
    manifest_bytes: &[u8],
) -> Result<()> {
    let bytes = read_regular(root, CHECKSUM_FILE)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|error| ConformanceError::new(format!("SHA256SUMS is not UTF-8: {error}")))?;
    if text.is_empty() || !text.ends_with('\n') || text.contains('\r') {
        return Err(ConformanceError::new("SHA256SUMS is not canonical text"));
    }
    let mut parsed = BTreeMap::new();
    let mut previous: Option<&str> = None;
    for line in text.lines() {
        let (digest, uri) = line
            .split_once("  ")
            .ok_or_else(|| ConformanceError::new("invalid SHA256SUMS separator"))?;
        if !is_sha256(digest)
            || !safe_relative_uri(uri)
            || previous.is_some_and(|value| value >= uri)
        {
            return Err(ConformanceError::new("invalid or unsorted SHA256SUMS entry"));
        }
        previous = Some(uri);
        if parsed.insert(uri.to_owned(), digest.to_owned()).is_some() {
            return Err(ConformanceError::new("duplicate SHA256SUMS URI"));
        }
    }
    let mut expected = BTreeMap::new();
    expected.insert(EVIDENCE_FILE.to_owned(), sha256(manifest_bytes));
    for artifact in &manifest.artifacts {
        expected.insert(artifact.uri.clone(), artifact.sha256.clone());
    }
    if parsed != expected {
        return Err(ConformanceError::new("SHA256SUMS differs from the manifest payload"));
    }
    Ok(())
}

fn validate_exact_file_set(
    root: &Path,
    manifest: &EvidenceManifest,
    mode: PublicationMode,
) -> Result<()> {
    let mut expected =
        manifest.artifacts.iter().map(|artifact| artifact.uri.clone()).collect::<BTreeSet<_>>();
    expected.insert(EVIDENCE_FILE.to_owned());
    expected.insert(CHECKSUM_FILE.to_owned());
    if mode == PublicationMode::Staged {
        expected.insert(INCOMPLETE_FILE.to_owned());
    }
    let actual = collect_files(root)?;
    if actual != expected {
        return Err(ConformanceError::new(format!(
            "bundle exact file set differs: expected={expected:?} actual={actual:?}"
        )));
    }
    Ok(())
}

fn validate_marker(root: &Path, mode: PublicationMode) -> Result<()> {
    match (mode, read_regular(root, INCOMPLETE_FILE)) {
        (PublicationMode::Staged, Ok(bytes)) if bytes == INCOMPLETE_CONTENT => Ok(()),
        (PublicationMode::Staged, Ok(_)) => {
            Err(ConformanceError::new("incomplete marker content differs"))
        }
        (PublicationMode::Staged, Err(error)) => {
            Err(ConformanceError::new(format!("staged publication lacks its marker: {error}")))
        }
        (PublicationMode::Published, Ok(_)) => {
            Err(ConformanceError::new("published bundle retains incomplete marker"))
        }
        (PublicationMode::Published, Err(_)) => Ok(()),
    }
}

fn validate_reference(reference: &ArtifactReference) -> Result<()> {
    if !safe_relative_uri(&reference.uri)
        || !is_sha256(&reference.sha256)
        || reference.size == 0
        || reference.size > MAX_ARTIFACT_BYTES
    {
        return Err(ConformanceError::new(format!(
            "malformed artifact reference: {}",
            reference.uri
        )));
    }
    Ok(())
}

fn prepare_empty_root(root: &Path) -> Result<()> {
    if root.exists() {
        let metadata = fs::symlink_metadata(root)?;
        if !metadata.is_dir()
            || metadata.file_type().is_symlink()
            || fs::read_dir(root)?.next().is_some()
        {
            return Err(ConformanceError::new(format!(
                "artifact root must be an empty real directory: {}",
                root.display()
            )));
        }
    } else {
        fs::create_dir_all(root)?;
    }
    sync_directory(root)
}

fn read_source(path: &Path, label: &str) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        ConformanceError::new(format!("cannot inspect source input {label}: {error}"))
    })?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.len() > MAX_ARTIFACT_BYTES
    {
        return Err(ConformanceError::new(format!(
            "source input is not a bounded regular file: {label}"
        )));
    }
    fs::read(path).map_err(Into::into)
}

fn write_artifact(root: &Path, uri: &str, bytes: &[u8]) -> Result<ArtifactReference> {
    write_new(root, uri, bytes)?;
    Ok(ArtifactReference {
        uri: uri.to_owned(),
        sha256: sha256(bytes),
        size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    })
}

fn write_new(root: &Path, uri: &str, bytes: &[u8]) -> Result<()> {
    if !safe_relative_uri(uri)
        || u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_ARTIFACT_BYTES
    {
        return Err(ConformanceError::new(format!("unsafe artifact publication URI {uri:?}")));
    }
    let path = root.join(uri);
    let parent = path.parent().ok_or_else(|| ConformanceError::new("artifact has no parent"))?;
    fs::create_dir_all(parent)?;
    reject_symlink_components(root, uri)?;
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    sync_directory(parent)
}

fn read_regular(root: &Path, uri: &str) -> Result<Vec<u8>> {
    if !safe_relative_uri(uri) {
        return Err(ConformanceError::new(format!("unsafe artifact URI {uri:?}")));
    }
    reject_symlink_components(root, uri)?;
    let path = root.join(uri);
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.is_file()
        || metadata.file_type().is_symlink()
        || metadata.len() > MAX_ARTIFACT_BYTES
    {
        return Err(ConformanceError::new(format!(
            "artifact is not a bounded regular file: {uri}"
        )));
    }
    fs::read(path).map_err(Into::into)
}

fn safe_relative_uri(uri: &str) -> bool {
    let path = Path::new(uri);
    !uri.is_empty()
        && !path.is_absolute()
        && path.components().all(|component| matches!(component, Component::Normal(_)))
}

fn reject_symlink_components(root: &Path, uri: &str) -> Result<()> {
    let mut path = root.to_path_buf();
    for component in Path::new(uri).components() {
        let Component::Normal(component) = component else {
            return Err(ConformanceError::new("unsafe artifact path component"));
        };
        path.push(component);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(ConformanceError::new(format!(
                    "artifact path contains a symlink: {}",
                    path.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn collect_files(root: &Path) -> Result<BTreeSet<String>> {
    let mut files = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let mut entries = fs::read_dir(&directory)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink() {
                return Err(ConformanceError::new(format!(
                    "bundle contains a symlink: {}",
                    path.display()
                )));
            }
            if metadata.is_dir() {
                pending.push(path);
            } else if metadata.is_file() {
                let relative = path
                    .strip_prefix(root)
                    .map_err(|error| ConformanceError::new(error.to_string()))?
                    .to_str()
                    .ok_or_else(|| ConformanceError::new("bundle contains a non-UTF-8 path"))?
                    .replace(std::path::MAIN_SEPARATOR, "/");
                if !safe_relative_uri(&relative) || !files.insert(relative.clone()) {
                    return Err(ConformanceError::new(format!(
                        "bundle contains an invalid or duplicate path: {relative}"
                    )));
                }
            } else {
                return Err(ConformanceError::new(format!(
                    "bundle contains a non-file entry: {}",
                    path.display()
                )));
            }
        }
    }
    Ok(files)
}

fn sync_directory(path: &Path) -> Result<()> {
    fs::File::open(path)?.sync_all()?;
    Ok(())
}

fn source_identity(repository_root: &Path) -> SourceIdentity {
    let revision = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(repository_root)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unversioned-local-tree".to_owned());
    let worktree_clean = Command::new("git")
        .args(["status", "--short"])
        .current_dir(repository_root)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .is_some_and(|output| output.stdout.is_empty());
    let exact_sha_qualified = worktree_clean
        && revision.len() == 40
        && revision.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase());
    SourceIdentity { revision, worktree_clean, exact_sha_qualified }
}
