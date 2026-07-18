# Refinement Obligations

The neutral model is not linked to either upstream crate graph. A real adapter
qualifies only by preserving the following observable transitions and evidence.

## vISA Adapter

The vISA side must:

- durably project reservation, freeze, prepared, decision, and thaw/closure
  receipt digests without becoming a second ownership ledger;
- bind snapshot ID/integrity, journal position, source state, component,
  profile, prepared authority/binding, destination state, effect cohort, and
  joint mapping before `PreparedFrozen`;
- require exact typed abort evidence before projecting abort/resume;
- keep source admission closed on unknown or commit;
- require terminal source closure before destination activation; and
- leave existing Stage 1-4 canonical wire shapes and registries unchanged.

## Nexus Adapter

The Nexus side must:

- create a crash-stable freeze token bound to the prior ownership reservation;
- serialize freeze with registration and first external publication on one
  linearization gate;
- retain immutable scope/cohort identity across service crash/rebind;
- reject stale binding, registry, scope, authority, and freeze generations
  before mutation;
- preserve reversible work until an abort/commit decision;
- implement idempotent thaw, close, query, and closure progress; and
- make close irreversible after commit while retaining unresolved cleanup
  obligations rather than fabricating closure.

The neutral coordinator never selects Nexus leaf-close order or reads its
internal reverse indexes.

## Ownership Service

The ownership service must:

- reserve before local freeze;
- seal one exact prepared binding set;
- choose one immutable abort or commit decision;
- retain terminal history for late/conflicting messages;
- return authoritative state after lost acknowledgement; and
- supply an external non-equivocation/freshness basis for any future rollback
  claim.

Absence from a lookup is not proof that a prior commit never occurred.

## Evidence Mapping

The handoff root maps a vISA continuity unit and operation cohort to a Nexus
scope and effect cohort. It never maps the whole handoff to one singular effect.
Per-operation records may refine one logical operation to multiple native
effects. Counts remain display indexes and are recomputed from retained
manifests.

The canonical `specs/joint-handoff/refinement-map.toml` keeps the neutral
abstract fault registry and the vISA concrete reference registry in separate
identity and digest domains. Its 16 mappings preserve case ID identity only;
they do not claim identical internal traces, terminal encodings, or adapter
qualification. The supplemental post-commit retained-tombstone recovery case
is a concrete extension and is non-normative to the 16-case abstract registry.

The historical `specs/joint-handoff/nexus-native-v1-refinement.toml` and its
companion Markdown freeze a self-contained field-level projection called
native-v1 when it was accepted. Its verifier independently recomputes canonical
request, payload, receipt, identity, and context digests from retained raw
exchanges. Native finite `u64` bindings remain native bindings; neutral SHA-256
digests are recomputed from retained neutral manifests rather than promoted from
those values.

This projection consumes externally verified ownership receipts. Native
requests, responses, queries, and integrity-only receipt hashes cannot create an
abort or commit decision, so the neutral artifact does not become an ownership
truth source. The registry remains exactly 16 normative cases plus one
non-normative supplemental case. That historical contract has no service-rebind
or retained-tombstone recovery operation, and process replacement loses its
in-memory Registry; those capabilities therefore fail closed and leave the
adapter unqualified rather than deleting or silently passing their cases.

The candidate
`specs/joint-handoff/nexus-effect-peer-native-v1-refinement-v2.toml` is the
separate mapping from the current frozen Nexus effect-peer native-v1 into the
unchanged neutral wire v1. It covers all 14 operations and receipts, including
binding epochs and same-scope crash/rebind adoption. A separately named
source-derived codec and local transcript oracle execute those relationships;
SHA-pinned raw producer captures from the exact Nexus revision also exercise
new-request-ID Prepare idempotence and the first commit-close authority
advance. The old-binding recovery cohort remains distinct from the neutral
frozen cohort. Its version, source pins, and non-qualification boundary are
normative; it does not retroactively change the historical mapping or evidence.
See `docs/NEXUS-NATIVE-V1-ERRATUM.md`.

This candidate maps the effect-peer JSON Lines process boundary only. The
separate unpublished `nexus-portal-abi` portal-v2 preview is neither consumed by
this mapping nor evidence of a kernel-wired provider backend. A later portal
adapter requires its own exact-version refinement and process/kernel evidence.

## Qualification Levels

```text
neutral Stage 0 model/oracle passes
  != vISA adapter refined
  != upstream canonical corpus or pinned Nexus process executed
  != Nexus adapter refined
  != exact-SHA joint system cell
  != cross-host or confidential continuity
```
