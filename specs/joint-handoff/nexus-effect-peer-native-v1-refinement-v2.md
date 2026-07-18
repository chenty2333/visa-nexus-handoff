# Current Nexus effect-peer native-v1 to neutral-v1 mapping v2

This candidate contract maps the current frozen Nexus effect-peer native-v1
boundary into the unchanged neutral wire v1. `v2` versions the mapping, not the
Nexus native wire. It does not introduce or claim a Nexus native-v2 protocol.

## Exact inputs

| Input | Exact binding |
| --- | --- |
| neutral wire | `visa-nexus-handoff.wire-contract.v1`, SHA-256 `29d9fff455b1697ef80959b22862668ca7e09c6bf077812362c265013daad040` |
| historical mapping | `visa-nexus-handoff.nexus-native-v1-refinement.v1`, SHA-256 `f054fa08d48b7eed8fef18c274a464f66443410e6698474ff721bfb1a6b5cbf5` |
| Nexus freeze introduction | revision `cb773539401107efe7a7ad036b80ff40d8ec305c` |
| Nexus source verified here | revision `a8c73f2f889825efa58e1fc43d9178ca06017882`, tree `0c0dc4f370d76a9ad0c87fe2141d74ac7de5316c` |
| Nexus effect-peer subtree | tree `ddc462b4bd4ce80267c66bebeede14faf40d2da5` |
| Nexus freeze contract | `status/effect-peer-native-v1.json`, SHA-256 `d9bec4547eb0d09a081033e619bb16179c36d992db2b754659594831e21737d2` |
| Nexus canonical snapshot | SHA-256 `036bfa21c9c1359755d9cf9a8223e39b7ea1d4793bf4fa948efbf75c9fa52b08` |

The local freeze JSON is a byte-for-byte source lock taken from that Git
object. It is not represented as an upstream release artifact. The verified
revision describes as `v0.1.0-46-ga8c73f2` and is not contained in a Nexus
release tag.

## Frozen population

The current Nexus contract has exactly 14 operations and 14 receipt kinds. In
addition to the historical mapping's 12 entries it contains `crash-service`
and `rebind-service`, with matching `service-crashed` and `service-rebound`
receipts. A 12-entry shape that retains the same upstream `.v1` schema IDs is
not compatible with this mapping and must fail closed.

Effect selectors for prepare, commit, complete, and publication acknowledgement
carry the current `binding_epoch`. Crash names the active binding, advances it
by exactly one epoch, and returns the complete live LEGACY old-binding recovery
cohort. This recovery cohort is not
the neutral handoff frozen cohort: crash/rebind can run without handoff freeze.
Rebind consumes that crashed binding, adopts exactly the same native identities
and generations under the new binding, and requires zero recovery members
remaining. Scope identity and authority epoch do not change merely because the
local service binding changes.

Prepare is idempotent for the same active, uncommitted selector even when the
retry uses a new request ID; this is distinct from exact request-ID replay of a
cached response. For each effect, the first successful commit retains its
`result`, `domain_revision`, and `commit_sequence`. A later successful commit
under a different request ID is accepted only when `registry_replay=true` and
all three retained values match the first committed payload exactly. The first
successful commit CloseStep advances the scope
authority epoch by exactly one, and all returned closure progress and later
queries report that successor epoch. Repeated CloseStep calls for the same
immutable decision do not advance authority again.

`effect-completed` is kernel-terminal effect evidence only. It may still carry
`publication_pending=true`; neutral closure cannot be inferred until the
required publication acknowledgement and later closure evidence are verified.
`close-step` may itself stage a terminal effect with
`publication_pending=true`; that ticket must likewise receive a later
`acknowledge-publication` before `Closed` is accepted.

Service crash/rebind records are binding and adoption evidence. They do not
mint an ownership decision or neutral authority receipt. Mapping a freeze,
thaw, or closure candidate still requires the corresponding neutral manifest
and externally verified typed ownership receipt.

`verified_mapping_context` values under `adapter-local-*` are retained adapter
verification context, not newly invented neutral wire fields, operations, or
receipt kinds. Crash/rebind mappings likewise target only an
`adapter-local-binding-transition`. The unchanged neutral wire carries a
freeze, thaw, or closure projection only after the adapter has verified those
native relationships; local binding transitions only affect accept/reject.

## Qualification boundary

This contract is `candidate-unqualified`:

- `adapter_qualification=false`;
- the source-derived current-v1 codec and locally generated positive/mutation
  transcripts are test-gated;
- SHA-pinned raw producer captures from a separately executed exact-revision
  Nexus process are replayed for new-request-ID Prepare idempotence and
  commit-close authority advancement;
- native SHA-256 chains provide integrity, not authenticity or freshness;
- the neutral verifier pins but does not independently regenerate the Nexus
  canonical snapshot;
- the ordinary neutral gate does not execute or authenticate the upstream
  fixture generator, the pinned Nexus process, or a real adapter; and
- process replacement, host reboot, retained device/tombstone recovery, and
  cross-host continuity remain outside this mapping.

Nexus must export the canonical snapshot corpus or a stable generator before
neutral verification can independently recompute the snapshot digest. Until
then the exact digest, source files, and source revision are provenance locks,
not an adapter qualification receipt.

## Build-versus-buy decision

The frozen upstream is already defined by strict Rust serde shapes, a canonical
fixture generator, and an exact snapshot digest. The neutral executable oracle
therefore uses a source-derived, separately named current-v1 serde codec with
`deny_unknown_fields` and the existing fixture-lock pattern instead of adding a
second runtime JSON Schema engine. The historical 12-operation codec remains
separate and unchanged. The source-derived codec retains the upstream
`MPL-2.0` file license; the independently written transcript oracle remains
under this repository's `Apache-2.0` license. The containing
`joint-conformance` package declares `Apache-2.0 AND MPL-2.0`, and the
MPL-2.0 text is retained at repository root.
[JSON Schema Draft 2020-12](https://json-schema.org/draft/2020-12) remains the
preferred portable-schema format if Nexus later exports a schema and corpus;
any such lane must declare its dialect and test a validator that implements the
used vocabulary. It must not replace the exact byte/source/snapshot bindings
above.
