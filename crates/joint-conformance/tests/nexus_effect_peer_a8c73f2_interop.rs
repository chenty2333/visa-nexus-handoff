use std::{cell::RefCell, collections::VecDeque};

use joint_conformance::{
    CurrentEffectPeerV1Disposition, CurrentEffectPeerV1RawExchange, NeutralOwnershipBranch,
    NeutralOwnershipReceiptBinding, NeutralOwnershipReceiptVerifier,
    load_nexus_effect_peer_native_v1_refinement_v2,
    validate_current_nexus_effect_peer_v1_transcript,
};
use sha2::{Digest as _, Sha256};

const SOURCE_REVISION: &str = "a8c73f2f889825efa58e1fc43d9178ca06017882";
const SOURCE_TREE: &str = "0c0dc4f370d76a9ad0c87fe2141d74ac7de5316c";
const EFFECT_PEER_TREE: &str = "ddc462b4bd4ce80267c66bebeede14faf40d2da5";
const PREPARE_REPLAY: &[u8] =
    include_bytes!("fixtures/nexus-effect-peer-a8c73f2-prepare-replay.tsv");
const PREPARE_REPLAY_SHA256: &str =
    "a97933f97cced604c80c60a0e9ef33cc265c540cf3dc270d4039d2304eae0d7e";
const CLOSE_AUTHORITY: &[u8] =
    include_bytes!("fixtures/nexus-effect-peer-a8c73f2-close-authority.tsv");
const CLOSE_AUTHORITY_SHA256: &str =
    "a7e9714d861874cd567e43921728d06fff9bc45791d3486103015885381ba9f5";

struct NoOwnership;

impl NeutralOwnershipReceiptVerifier for NoOwnership {
    fn verify_neutral_ownership_receipt(
        &self,
        _binding: NeutralOwnershipReceiptBinding,
    ) -> Result<(), String> {
        Err("prepare replay must not consult the ownership verifier".to_owned())
    }
}

struct ExactOwnership(RefCell<VecDeque<NeutralOwnershipReceiptBinding>>);

impl ExactOwnership {
    fn new(bindings: impl IntoIterator<Item = NeutralOwnershipReceiptBinding>) -> Self {
        Self(RefCell::new(bindings.into_iter().collect()))
    }

    fn assert_drained(&self) {
        assert!(self.0.borrow().is_empty(), "expected ownership receipt was not consumed");
    }
}

impl NeutralOwnershipReceiptVerifier for ExactOwnership {
    fn verify_neutral_ownership_receipt(
        &self,
        binding: NeutralOwnershipReceiptBinding,
    ) -> Result<(), String> {
        let expected = self
            .0
            .borrow_mut()
            .pop_front()
            .ok_or_else(|| format!("unexpected ownership binding: {binding:?}"))?;
        if binding != expected {
            return Err(format!("expected {expected:?}, observed {binding:?}"));
        }
        Ok(())
    }
}

#[test]
fn raw_producer_captures_are_bound_to_the_exact_nexus_source_revision() {
    let mapping = load_nexus_effect_peer_native_v1_refinement_v2().unwrap();
    assert_eq!(mapping.nexus_wire.source_revision, SOURCE_REVISION);
    assert_eq!(mapping.nexus_wire.source_tree, SOURCE_TREE);
    assert_eq!(mapping.nexus_wire.effect_peer_tree, EFFECT_PEER_TREE);
    assert_eq!(sha256(PREPARE_REPLAY), PREPARE_REPLAY_SHA256);
    assert_eq!(sha256(CLOSE_AUTHORITY), CLOSE_AUTHORITY_SHA256);
    assert_eq!(parse_capture(PREPARE_REPLAY).len(), 4);
    assert_eq!(parse_capture(CLOSE_AUTHORITY).len(), 9);
}

#[test]
fn pinned_nexus_accepts_prepare_replay_under_a_new_request_id() {
    let report = validate_current_nexus_effect_peer_v1_transcript(
        &parse_capture(PREPARE_REPLAY),
        &NoOwnership,
    )
    .unwrap();

    assert_eq!(report.exchanges, 4);
    assert_eq!(report.successful_receipts, 4);
    assert_eq!(report.native_errors, 0);
    assert_eq!(report.exact_replays, 0);
    assert_eq!(report.dispositions, vec![CurrentEffectPeerV1Disposition::AdapterLocalEvidence; 4]);
}

#[test]
fn pinned_nexus_commit_close_advances_the_reported_authority_epoch_exactly_once() {
    let ownership = ExactOwnership::new([
        NeutralOwnershipReceiptBinding {
            branch: NeutralOwnershipBranch::Prepare,
            handoff_id: 20,
            freeze_generation: None,
            log_identity: 21,
            position: 22,
            service_incarnation: 23,
            key_identity: 24,
            request_digest: 25,
        },
        NeutralOwnershipReceiptBinding {
            branch: NeutralOwnershipBranch::Commit,
            handoff_id: 20,
            freeze_generation: Some(1),
            log_identity: 21,
            position: 26,
            service_incarnation: 23,
            key_identity: 24,
            request_digest: 25,
        },
        NeutralOwnershipReceiptBinding {
            branch: NeutralOwnershipBranch::Commit,
            handoff_id: 20,
            freeze_generation: Some(1),
            log_identity: 21,
            position: 26,
            service_incarnation: 23,
            key_identity: 24,
            request_digest: 25,
        },
    ]);

    let report = validate_current_nexus_effect_peer_v1_transcript(
        &parse_capture(CLOSE_AUTHORITY),
        &ownership,
    )
    .unwrap();

    ownership.assert_drained();
    assert_eq!(report.exchanges, 9);
    assert_eq!(report.successful_receipts, 9);
    assert_eq!(report.native_errors, 0);
    assert_eq!(
        report.dispositions[5],
        CurrentEffectPeerV1Disposition::CandidateClosureProgressRequiresNeutralManifest
    );
    assert_eq!(
        report.dispositions[7],
        CurrentEffectPeerV1Disposition::CandidateClosureRequiresNeutralManifest
    );
    assert_eq!(report.dispositions[8], CurrentEffectPeerV1Disposition::AdapterLocalObservation);
}

fn parse_capture(bytes: &[u8]) -> Vec<CurrentEffectPeerV1RawExchange> {
    assert_eq!(bytes.last(), Some(&b'\n'), "capture must end with LF");
    std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(|line| {
            let (request, response) = line.split_once('\t').expect("one TSV separator");
            assert!(!response.contains('\t'), "capture line has more than one TSV separator");
            assert!(!request.is_empty() && !response.is_empty(), "capture frame is empty");
            CurrentEffectPeerV1RawExchange {
                request: request.as_bytes().to_vec(),
                response: response.as_bytes().to_vec(),
            }
        })
        .collect()
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
