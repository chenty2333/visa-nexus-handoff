# vISA/Nexus Joint Handoff Artifact

This repository is the neutral composition artifact for a bounded handoff
between vISA portable state continuity, a durable ownership decision service,
and a Nexus-style descendant-effect closure boundary.

It owns the joint handshake, refinement obligations, fixed fault registry, and
evidence semantics. It does not own either upstream state machine or copy an
upstream ownership ledger.

## Status

Joint Protocol Stage 0 is implemented:

- a bounded TLA+ safety and conditional-progress model;
- an expected rollback/fork counterexample;
- a pure Rust executable oracle;
- a fixed 16-case fault matrix, including pre-commit abort preservation of
  source-local uncommitted work;
- semantic trace replay and a retained mutation corpus; and
- a fail-closed, exact-file, relocation-safe evidence bundle.

The accepted 16-case neutral implementation revision is
`873880c706c01ef25caad755224af266fcb4d43a`. Its pushed CI and downloaded
artifact passed the same independent verifier. The earlier 15-case receipt
remains historical evidence for revision `339f96fa...`; downstream
qualification must cite the 16-case revision. This status applies only to the
neutral abstract claim described below.

A bundle records `exact_sha_qualified=true` only when the gate runs from a clean
40-hex Git revision. Pushed CI and downloaded-artifact verification qualify
that exact neutral revision; real vISA and Nexus adapter refinement remain
separate downstream gates, not claims of this repository.

## Protocol Shape

```text
OwnedSource
  -> PrepareIntent
  -> Freezing
  -> FreezeReady | FrozenBlocked
  -> DestinationPrepared
  -> PreparedFrozen
      -> AbortDecided -> Thawed -> SourceActive
      -> CommitDecided
           -> SourceClosed -> DestinationActive
           -> ClosureRetained -> SourceClosed -> DestinationActive
```

Unknown ownership outcome always remains frozen. A commit decision transfers
ownership but does not activate the destination. Only exact source-closure
evidence permits activation.

## Run

Prerequisites are Java and the pinned Rust toolchain. TLC itself is vendored and
checked byte-for-byte.

```sh
scripts/gate.sh
```

To retain evidence at a chosen empty path:

```sh
scripts/gate.sh --artifact-root target/stage0-evidence
cargo run --locked -p joint-tool -- verify target/stage0-evidence
```

The gate runs workspace formatting, Clippy with warnings denied, all tests,
TLC safety/progress/counterexample checks, evidence publication, independent
semantic replay, and verification before and after a directory relocation.

## Claim Boundary

The only Stage 0 result is `bounded-joint-handoff-refinement-v1` for the
abstract model and fixed registry under a non-equivocating ownership log and a
fail-closed freeze projection.

It is not evidence of a production vISA adapter, a production Nexus adapter,
cross-host execution, host-reboot recovery, cryptographic receipt verification,
an implemented rollback-resistant log, TEE/KMS integration, confidentiality,
or vISA Stage 5 completion. See [PREFLIGHT.md](docs/PREFLIGHT.md) and
[VALIDATION.md](docs/VALIDATION.md).

The bundled historical Nexus native-v1 refinement contract freezes an
independently recomputable self-contained field mapping, not adapter
qualification or ownership authority. The candidate mapping v2 separately
binds the current frozen 14-operation Nexus effect-peer native-v1 to the
unchanged neutral wire v1. Its source-derived codec and local transcript oracle
exercise strict request/response shapes, receipt chains, binding epochs,
old-binding crash/rebind recovery cohorts, publication ACK ordering, and the
external ownership-receipt boundary. SHA-pinned raw captures from a separately
executed Nexus `a8c73f2` process additionally cover new-request-ID Prepare
idempotence and the first commit-close authority-epoch advance. The ordinary
gate replays those captured bytes; it does not execute or authenticate the
pinned process and does not qualify an adapter. See
[NEXUS-NATIVE-V1-ERRATUM.md](docs/NEXUS-NATIVE-V1-ERRATUM.md).

## Licensing

Unless a file says otherwise, this repository is licensed under Apache-2.0.
The source-derived current Nexus effect-peer codec at
`crates/joint-conformance/src/nexus_native/current_effect_peer_wire_v1.rs`
retains its upstream MPL-2.0 file license. The `joint-conformance` package
therefore declares `Apache-2.0 AND MPL-2.0`; the complete MPL-2.0 text is
retained in `LICENSE-MPL-2.0`.
