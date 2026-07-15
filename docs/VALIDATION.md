# Validation

## Canonical Gate

```sh
scripts/gate.sh --artifact-root target/stage0-evidence
```

The gate runs:

1. workspace `rustfmt`, Clippy with warnings denied, and all locked tests;
2. fixed-registry validation and all 15 deterministic schedules;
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

- exact upstream/contract pins, canonical wire contract, refinement map, and
  the accepted fault registry;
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
