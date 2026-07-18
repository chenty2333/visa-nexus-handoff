# Validation

## Canonical Gate

```sh
scripts/gate.sh --artifact-root target/stage0-evidence
```

The gate runs:

1. workspace `rustfmt`, Clippy with warnings denied, and all locked tests;
2. fixed-registry validation and all 16 deterministic schedules;
3. 128 property schedules over arbitrary bounded event sequences;
4. the 10-case semantic trace mutation corpus;
5. TLC safety, conditional progress, and expected rollback counterexample;
6. fail-closed evidence publication and semantic replay; and
7. published verification before relocation, after relocation, and after
   restoration to the original path.

## Formal Lanes

`JointHandoffSafetyMC.cfg` enables modeled process crashes and acknowledgement
loss while disabling authority-log rollback. It checks the full safety
invariant set.

`JointHandoffProgressMC.cfg` disables permanent crash/message loss and applies
weak fairness to decision delivery, thaw, close, retained-close recovery, and
activation. Its liveness claim is conditional on those recovery assumptions.

`JointHandoffRollbackCounterexampleMC.cfg` enables a deliberately invalid log
rollback and must fail exactly at `NoForkedAuthorityHistory`. A missing or
different counterexample fails the gate.

## Evidence Contract

A bundle contains:

- exact upstream/contract pins, canonical wire contract, refinement map, Nexus
  native-v1 field-level contract, and the accepted fault registry;
- the normative TLA+ module/configurations and raw logs;
- the vendored TLC JAR, upstream provenance, import record, checksum, and
  license;
- one raw typed trace per fixed case;
- the independently rerun mutation report;
- a strict evidence manifest and sorted `SHA256SUMS`.

Publication begins with `bundle-incomplete`. Every payload uses a clean relative
URI, create-new publication, bounded regular files, SHA-256 and size. The staged
verifier checks the marker and exact population before publication removes and
syncs it. A published bundle rejects markers, symlinks, path escapes,
unmanifested entries, unknown JSON fields, digest drift, registry drift, false
state hashes, event substitution, outcome forgery, unknown-decision thaw, and
equivocal terminal receipts.

The verifier replays each raw event through the model and recomputes every
transition, failure-atomic rejection, invariant, terminal state, and assertion.
It does not trust pass booleans or classification counts. It is independent of
publisher summaries, not an organizationally independent implementation.

## Historical Nexus Native v1 Lane

The exact-file bundle includes
`specs/joint-handoff/nexus-native-v1-refinement.toml` and its companion Markdown.
The accepted machine-contract SHA-256 is
`f054fa08d48b7eed8fef18c274a464f66443410e6698474ff721bfb1a6b5cbf5`;
the canonical loader and focused test independently recompute that value.
The strict parser rejects any change to the accepted schema, mapping population,
16 normative plus one supplemental registry boundary, or unsupported-capability
set. Focused transcript tests recompute canonical JSON Lines, the request/payload
and contiguous receipt chain, domain-separated identity projections, complete
freeze context, exact replay, and failure-atomic request-ID conflict behavior.
The bundle mutation test also replaces each native-v1 contract input before and
after relocation and requires verification to fail closed.

This lane proves only conformance to its historical self-contained mapping. It
does not qualify a Nexus adapter, authenticate the peer process, or make native
receipts ownership truth. The normative service-rebind case and non-normative
retained-tombstone recovery case remain unsupported by that historical
contract; process replacement, retained status, timeout, and EOF therefore
cannot produce a neutral authority receipt.

## Current Nexus effect-peer native-v1 mapping v2 lane

The normal Rust gate also loads the candidate v2 mapping and its byte-exact
Nexus freeze-contract source lock. It verifies the neutral wire digest,
historical-contract digest, Nexus source/tree/subtree pins, freeze-contract and
canonical-snapshot digests, and ordered 14-operation/receipt populations. A
separately named source-derived current-v1 codec and stateful local transcript
oracle additionally check compact byte-exact JSON, strict fields, command to
receipt pairing, contiguous digest chains, exact replay/conflict behavior,
stale selectors, exact one-step crash binding advancement, complete old-binding
recovery cohorts and exact adoption, publication ACK before closure, exact
freeze-cohort readiness, operation-specific closure progress, and externally
verified ownership inputs. Semantic mutation receipts are re-digested so
failures reach the intended relationship rather than stopping at a broken
checksum. The local fixture suite also distinguishes crash -> freeze -> thaw ->
rebind from an invalid frozen rebind, checks exact thaw replay and immutable
decisions, and accepts kernel completion/publication ACK while the user-space
service remains crashed.

Two raw producer captures from a separately executed Nexus process at exact
revision `a8c73f2f889825efa58e1fc43d9178ca06017882` are also test-gated through
the public transcript consumer. Their own SHA-256 locks cover Prepare
idempotence under a new request ID and the first commit CloseStep advancing the
reported authority epoch from 7 to 8. The close capture supplies and checks the
full external Prepare and Commit ownership inputs; it does not replace them
with native truth or copy the Nexus registry/ledger into this repository.

This lane is intentionally excluded from the historical Stage 0 evidence
bundle and remains `candidate-unqualified`. The neutral repository does not yet
receive an upstream-exported canonical corpus, so it pins but does not
independently regenerate the Nexus snapshot digest. The ordinary gate replays
the checked-in producer bytes but does not execute or authenticate the pinned
Nexus process or a real adapter.

The mapped layer is specifically the same-boot `nexus-effect-peer` JSON Lines
process boundary. Nexus also contains an unpublished `nexus-portal-abi` v0.1.0
crate for a bounded portal-v2 preview. That ABI is not an input to mapping v2,
and its presence is not evidence that a kernel portal or provider backend is
wired to it.

## Bootstrap Receipt

On 2026-07-15, before exact-SHA qualification:

- safety: 55,133 generated / 10,704 distinct states, depth 20;
- progress: 404 generated / 304 distinct states, depth 14;
- rollback: expected 16-state violation trace, including sealed preparation,
  abort/thaw, a new source publication, history rollback, and stale activation;
- Rust: 15/15 fixed cases and all retained mutations accepted by the gate;
- evidence: 35 files, approximately 4.5 MiB, accepted before and after a real
  directory rename.

These numbers are the bootstrap receipt and may change with the model. Its
bundle correctly recorded `revision=unversioned-local-tree` and
`exact_sha_qualified=false`; it is not the pushed acceptance receipt.

An exact Stage 0 revision closes only after a clean commit, pushed CI,
downloaded artifact verification, and a recorded closure receipt. No neutral
result claims real vISA/Nexus integration.

## Exact-SHA Closure Receipt

Neutral Stage 0 closed on 2026-07-15 for accepted implementation revision
`339f96fa9d081238621fb3fd9c0daf6a6d3eb7e6`.

- GitHub Actions run: `29422551922`, job `87376478218`, conclusion `success`;
- artifact: `8345848427`, 4,171,410 bytes, expires 2026-07-29;
- GitHub artifact digest:
  `sha256:add28f0570070c20e90773731677f55ca4d528e7c6252f72a6b6a3d6b24cf38b`;
- downloaded bundle ID: `joint-handoff-7560980aaf2de126a176d03c`;
- downloaded `evidence.json` SHA-256:
  `33b2e4f246c71799054f5a0c913e51ccace2603e0a0db6587a411a5e55cb2cc2`;
- abstract registry SHA-256:
  `4cd85c9aea5178d62f281179157cbded70ce9377e65bcffc667fa7929f281436`;
- source identity: clean exact revision with `exact_sha_qualified=true`; and
- downloaded-artifact verification: `joint-tool verify` passed.

The later commit containing this receipt is documentation lineage, not the
accepted implementation revision. This receipt closes only the neutral
`bounded-joint-handoff-refinement-v1` model/oracle/bundle. It does not qualify a
vISA adapter, a Nexus adapter, cross-host execution, host reboot, cryptographic
authentication, rollback resistance, TEE/KMS behavior, or confidentiality.

## Sixteen-Case Amendment Closure Receipt

The normative `precommit-abort-preserves-uncommitted-effect` amendment closed
on 2026-07-16 for accepted implementation revision
`873880c706c01ef25caad755224af266fcb4d43a`.

- GitHub Actions run: `29433027304`, job `87412563666`, conclusion `success`;
- artifact: `8350187442`, 4,173,087 bytes, expires 2026-07-29;
- GitHub artifact digest:
  `sha256:1258853b2491c44c425ec2ffd491aac64f7684e5151bd427ea740ffceba35901`;
- downloaded bundle ID: `joint-handoff-230e3d86223cdb371b696fed`;
- downloaded `evidence.json` SHA-256:
  `6e3f6d1178e4f352a153db9061246e7ff3f39f82dabe49b9514d4035aaa9a811`;
- abstract registry SHA-256:
  `aa3c3671eec4cf87e9d09482a7d37619a289719187d9e97756cfe1773d431110`;
- vISA concrete reference-registry snapshot SHA-256:
  `4bc9c66bd88659a59407e1d296d8df101c0ada14598e759c66713583501d7485`;
- refinement-map SHA-256:
  `5f2136a2dcb63e836194fbbac3561d2a2b577fb28405701eb6a8e4a4048c8f80`;
- source identity: clean exact revision with `exact_sha_qualified=true`; and
- downloaded-artifact verification: `joint-tool verify` passed for all 16
  cases, the mutation corpus, formal logs, exact inventory, and checksums.

The prior 15-case receipt remains historically valid only for revision
`339f96fa...`. The later commit containing this amendment receipt is
documentation lineage, not the accepted implementation revision. This receipt
still closes only the neutral abstract model/oracle/bundle. It does not qualify
either adapter or add cross-host, host-reboot, cryptographic, rollback,
TEE/KMS, confidentiality, or production claims.

## Native-v1 Empty-Scope Correction Closure Receipt

The native-v1 field mapping successor closed on 2026-07-16 for accepted
implementation revision `f4a8211f0e5fde13e0f6101be3c3322854458c79`, tree
`a65f264bb7eaf390cbd6285d791b4f7f43e9be25`.

- GitHub Actions run: `29476495326`, job `87550513459`, conclusion `success`;
- artifact: `8366758594`, 4,179,689 bytes, expires
  2026-07-30T06:22:52Z;
- GitHub artifact digest, independently reproduced from the downloaded ZIP:
  `sha256:11cf7d0ee11eccf2acddfa3e91cabf73071cbb4422a38f7c6aec762a48238489`;
- downloaded bundle ID: `joint-handoff-eecb2b2ce2ffe26a6e6229c9`;
- downloaded `evidence.json` SHA-256:
  `5aa98e84200350ac31ba6482eb9a084d79307077162bdd5eede5fb21026f17dd`;
- machine-contract SHA-256:
  `f054fa08d48b7eed8fef18c274a464f66443410e6698474ff721bfb1a6b5cbf5`;
- abstract registry SHA-256:
  `aa3c3671eec4cf87e9d09482a7d37619a289719187d9e97756cfe1773d431110`;
- source identity: clean exact revision with `exact_sha_qualified=true`; and
- downloaded-artifact verification: `joint-tool verify` passed after extraction
  under an independent root and again after moving the complete directory.

This successor permits `frozen_scope_revision=0` only for a newly created empty
scope, while retaining nonzero requirements for identity/generation fields and
monotonic progress. It does not change the 16-case abstract registry or the
case-identity refinement map, and it still declares
`adapter_qualification=false`. The later commit containing this receipt is
documentation lineage, not the accepted implementation revision. No neutral
result qualifies vISA or Nexus adapters, cross-host execution, host reboot,
cryptographic authenticity or freshness, rollback resistance, TEE/KMS,
confidentiality, or production readiness.
