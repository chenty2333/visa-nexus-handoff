# Joint Protocol

This document and `specs/joint-handoff/joint-handoff-wire-v1.md` define the
canonical neutral Stage 0 protocol. The reviewed vISA Feature 009 snapshot was
an analysis input, not the owner of this contract. Wire encoding and native
authentication remain adapter concerns; the neutral boundary consumes strictly
verified typed receipts.

## Order

```text
ownership.reserve(key, expected_owner_version)
  -> PrepareIntentReceipt

visa.freeze(key, prepare_intent_receipt)
  -> VisaFreezeReceipt

projection.record_effect_freeze_attempt(
    key,
    effect_freeze_request_digest,
    visa_freeze_receipt
)
  -> durable local obligation

effects.freeze(scope, key, prepare_intent_receipt)
  -> EffectFreezeReceipt(ready | blocked)

destination.prepare(snapshot, visa_freeze_receipt, effect_freeze_receipt)
  -> DestinationPreparedReceipt

ownership.seal(reservation, all_prepared_bindings)
  -> OwnershipPreparedReceipt

ownership.abort(...) | ownership.commit(...)
  -> one immutable terminal decision receipt

effects.thaw(freeze, abort_receipt)
  -> EffectThawReceipt

effects.close(freeze, commit_receipt)
  -> EffectClosureProgressReceipt | EffectClosureReceipt

visa.source_fence(freeze, commit_receipt, closure_receipt)
  -> VisaSourceFenceReceipt

destination.activate(prepared, commit, closure, source_fence)
  -> VisaDestinationActivationReceipt
```

The reservation precedes both freezes so a coordinator crash after either
local gate closes can still obtain an exact authoritative abort. The vISA
freeze is durably recorded before the effect-freeze attempt, and that attempt
is durably recorded before the request can reach the effect peer. An unknown
effect-freeze outcome is therefore an unresolved obligation, not evidence that
the effect gate remained open. `PreparedFrozen` is not sealed until both freeze
receipts and destination preparation are bound.

## Typed Identities

The abstract model preserves distinct fields corresponding to:

- continuity unit and never-reused handoff ID;
- source and destination identity and lease epochs;
- ownership service identity, incarnation, and state sequence;
- reservation and prepared-record identity;
- registry instance, scope identity/generation, authority epoch, and freeze
  generation;
- snapshot/source-state identity and destination-prepared identity; and
- immutable effect cohort identity, distinct from mutable closure revision.

Numerically equal values from different domains are never interchangeable.

## Request and Receipt Rules

Every mutating operation is keyed by:

```text
(handoff_id, operation_kind, request_digest, expected_state_sequence)
```

The same tuple is idempotent. A different request digest for the same handoff
and operation is a conflict. Abort and commit are mutually exclusive. Thaw and
close are mutually exclusive. Duplicate close and activation return the same
semantic result without advancing closure twice.

Receipt consumers validate issuer/incarnation, handoff, source/destination,
lease epochs, reservation, prepared digest, scope lineage, registry instance,
freeze generation, state sequence, and parent-receipt digest. Callers cannot
supply a boolean such as `verified=true`.

`previous_digest` links only receipts in the same issuer, incarnation, key, and
log namespace. Cross-issuer causality is carried by typed payload references;
it is never represented by splicing two issuers into one synthetic hash chain.

The four issuer identities are fixed for a handoff. A service binding, scope
generation, or freeze generation may advance where the operation permits it,
but changing a signer incarnation requires abandoning that reservation and
starting a new handoff.

## Historical Nexus Native v1 Projection

`specs/joint-handoff/nexus-native-v1-refinement.toml` freezes the deterministic
field-level projection from the Nexus native-v1 JSON Lines protocol into this
neutral protocol. Each retained request and response is one bounded canonical
LF-terminated line. The verifier recomputes the request, tagged-payload, receipt,
parent-chain, identity-domain, and complete freeze-context bindings rather than
trusting adapter summaries.

Successful native receipts form one contiguous chain from sequence one. An
exact request replay must return byte-identical response bytes; reusing a
request ID with different canonical bytes must fail without a receipt or state
transition. Timeout or EOF after a request may have been written is
`OutcomeUnknown`, so the source remains frozen pending exact replay or a
chain-bound observation.

Native `NativePrepareIntent` and `NativeOwnershipDecision` values are projections
of separately verified typed ownership receipts. A native query is observation
only, and neither a query nor an integrity-only native checksum can mint an
ownership decision or neutral authority receipt. In this historical
self-contained contract, retained status, service/process rebind, and process
replacement do not satisfy the neutral recovery obligations; they fail closed
and keep destination activation blocked.

## Current Nexus effect-peer native-v1 mapping v2

The versioned candidate contract
`specs/joint-handoff/nexus-effect-peer-native-v1-refinement-v2.toml` maps the
current frozen Nexus effect-peer native-v1 into the same neutral wire v1. The
mapping version is v2; the upstream wire remains native-v1. It pins Nexus
revision `a8c73f2...`, the freeze contract, its canonical snapshot digest, and
all 14 operation/receipt pairs. It includes exact binding-epoch rules plus
same-scope service crash/rebind and adoption evidence.

The executable local oracle uses a separately named source-derived current-v1
codec. It validates byte-exact frames, receipt chaining, old-binding recovery
cohort adoption, stale-binding rejection, and publication ACK before final
closure. The crash recovery cohort is not the neutral frozen handoff cohort.
Neutral freeze/thaw/close interpretation still requires an external verified
ownership receipt and, where applicable, the neutral manifest.

Those epochs and crash/rebind transitions remain adapter-local verification
context. They gate later projections but do not add neutral operations or
receipts to wire v1.

The mapping remains unqualified because the neutral gate does not yet execute
an upstream-exported canonical corpus, the pinned Nexus process, or a real
adapter. The exact distinction and fail-closed supersession rule are recorded in
`docs/NEXUS-NATIVE-V1-ERRATUM.md`.

## Freeze and Closure

Freeze serializes with first external publication. It captures an immutable
cohort and prevents new registration/publication under the frozen authority.
Committed effects must be quiesced or classified before readiness; unresolved
pre-commit tombstones produce `FrozenBlocked` and cannot be committed.
Registered or prepared work that has not crossed the external publication
boundary remains reversible until the ownership decision. An abort/thaw must
restore its ability to run or retry; only a commit may make its cancellation
irreversible.

After commit, a retained closure is an irreversible cleanup obligation. It
keeps the destination inactive and cannot turn the decision into abort. A later
fresh closure revision may resolve it and issue the terminal closure receipt.

## Recovery

- unavailable or unknown ownership result: remain frozen;
- unknown effect-freeze result: retain the durable attempt and query or retry
  that exact request; an ownership abort alone is not enough to thaw;
- authoritative abort: thaw only the exact freeze generation;
- authoritative commit: close only the exact freeze generation;
- retained closure: keep destination inactive and continue recovery;
- source closed: project the decision and then activate destination; and
- inconsistent receipt chain: fail closed and report conflict.
