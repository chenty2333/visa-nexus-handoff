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

The byte-exact local freeze JSON is a source lock from Nexus revision
`a8c73f2f889825efa58e1fc43d9178ca06017882`, not an upstream release artifact.
That revision is 46 commits after Nexus `v0.1.0` and is not contained in a
release tag. The freeze itself was introduced at
`cb773539401107efe7a7ad036b80ff40d8ec305c`.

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

This lane does not yet recompute the Nexus canonical snapshot independently.
Nexus still needs to export its canonical corpus or stable generator. Therefore
mapping v2 remains `candidate-unqualified` and cannot be cited as adapter
qualification, native authenticity, or release evidence.
