# Nexus native-v1 mapping erratum and supersession

## Erratum

The historical neutral contract
`visa-nexus-handoff.nexus-native-v1-refinement.v1` was accepted before Nexus
froze `nexus-effect-peer-native-v1`. It is a self-contained 12-operation mirror
and correctly records the evidence earned at neutral revision `f4a8211...`.
It does **not** describe the later frozen Nexus effect-peer native-v1 shape.

Nexus subsequently froze the upstream `.v1` schemas at `cb77353...` with 14
operations and 14 receipt kinds. The frozen shape added binding epochs to
effect selectors/commit/completion and included service crash/rebind commands
and receipts. Reusing the same upstream `.v1` schema identifiers does not make
the earlier 12-operation mirror wire-compatible with this later freeze.

## Versioned supersession

| Contract | Meaning | Status |
| --- | --- | --- |
| neutral wire `visa-nexus-handoff.wire-contract.v1` | composition protocol; neither upstream state machine | unchanged, canonical |
| `visa-nexus-handoff.nexus-native-v1-refinement.v1` | historical self-contained 12-operation mapping and its earned evidence | historical, preserved |
| `visa-nexus-handoff.nexus-effect-peer-native-v1-refinement.v2` | current Nexus effect-peer native-v1 to neutral-v1 mapping | candidate, unqualified |

The mapping v2 is a new contract. It does not rename or rewrite the v1 TOML,
Markdown, Rust verifier, `f4a8211` source binding, evidence bundle, or closure
receipt. Historical verification continues to use those exact files and
digests. Current adapter work must use the v2 mapping and the codec for the
current frozen Nexus source; it must not use the historical neutral wire mirror
as if it were that codec.

The current codec is deliberately crate-private and separately named. The
digest- and cross-binding-verified mapping wrapper is the preferred public
entry, while consumers submit raw frames to the current-v1 transcript verifier;
raw parse helpers are crate-private and cannot substitute for the source lock.

The byte-exact local freeze JSON is a source lock from Nexus revision
`a8c73f2f889825efa58e1fc43d9178ca06017882`, not an upstream release artifact.
That revision is 46 commits after Nexus `v0.1.0` and is not contained in a
release tag. The freeze itself was introduced at
`cb773539401107efe7a7ad036b80ff40d8ec305c`.

## Mapped layer, not an inferred kernel ABI

Mapping v2 targets the same-boot `nexus-effect-peer` bounded JSON Lines process
boundary and its 14-operation native-v1 serde shapes. The pinned Nexus revision
also contains `nexus-portal-abi` v0.1.0, an unpublished `no_std` portal-v2
preview. Its own boundary explicitly requires a future Registry-backed kernel
or provider adapter. It is not consumed here, and its presence is not evidence
that the Nexus kernel is wired to portal v2. Any later portal mapping needs a
separate versioned contract and real backend evidence.

## Fail-closed rule

Consumers selecting mapping v2 must verify all of the following before parsing
or mapping native records:

1. the neutral wire digest;
2. the exact Nexus source revision/tree and effect-peer subtree;
3. the freeze-contract byte digest and canonical-snapshot digest;
4. the ordered 14-operation and 14-receipt populations; and
5. every binding-epoch, crash-cohort, and rebind-adoption relationship.

Missing crash/rebind entries, missing binding fields, an unknown field, a
changed source pin, or a 12-entry object retaining the same `.v1` schema ID is
an incompatible contract. The result is rejection and continued fencing, not a
fallback to the historical mapping.

Binding epochs and crash/rebind transitions remain adapter-local verified
context. They affect whether a later freeze, thaw, query, or closure projection
is accepted; they do not add neutral operations, receipts, or a copied Nexus
ledger to neutral wire v1.

The service-crash cohort is specifically the complete live LEGACY old-binding
recovery cohort, not the neutral frozen handoff cohort. Crash advances the
binding by exactly one epoch. Freeze remains valid while the service is crashed,
but rebind remains fenced until an abort decision thaws admission. Kernel
completion and publication ACK can still consume their exact commit receipt or
ticket while the user-space service is absent, removing terminal members from
the later recovery cohort.

Prepare is idempotent for the same active, uncommitted current-binding selector
under a new request ID; this is not the cached-response rule for exact request
replay. The first successful CloseStep carrying the verified commit decision
advances authority by exactly one epoch, and its closure progress plus later
queries report that successor. Repeating the same immutable close decision does
not advance authority again.

The frozen handoff cohort is the handoff-candidate index, not merely the live
effect set: a terminal effect with publication pending remains in the cohort
until its exact ACK. Repeated freeze preserves immutable freeze context while
recomputing readiness. Closing, retained, aborted, and closed observations must
follow the corresponding exact external decision; only `close-step`, never a
query, may first establish `Closed`. Freeze/thaw/close candidates require the
caller's external neutral ownership-receipt verifier; native fields never
self-assert authority.

This lane does not yet recompute the Nexus canonical snapshot independently.
Nexus still needs to export its canonical corpus or stable generator. Therefore
mapping v2 remains `candidate-unqualified` and cannot be cited as adapter
qualification, native authenticity, upstream-process execution, or release
evidence.

The regression suite does replay two SHA-pinned raw transcript prefixes that
were captured from a separately executed process at the exact pinned Nexus
revision: one for new-request-ID Prepare idempotence and one for the first
commit-close authority advance. Those captures are producer/consumer evidence,
not ordinary-gate execution or authentication of the upstream process.
