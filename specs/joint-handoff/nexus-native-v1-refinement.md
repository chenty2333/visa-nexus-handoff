# Nexus Native v1 Refinement

Status: normative field-level mapping contract; not adapter qualification.

This document and `nexus-native-v1-refinement.toml` freeze the independently
recomputable mapping from the Nexus `nexus.effect-peer.*.v1` JSON Lines boundary
to the neutral joint-handoff wire. They do not import the Nexus state machine,
make the neutral artifact an ownership service, or claim that a process adapter
has passed the fixed fault registry.

## Trust boundary

The native receipt chain labels itself
`sha256-integrity-only-not-authenticity`. Its checksums prove internal byte
consistency, not process identity, source revision, freshness, or ownership
authority. Before any neutral typed receipt exists, a downstream verifier must
separately pin the executed process, executable digest, Nexus source revision,
transport endpoint, and same-boot process lifetime.

`NativePrepareIntent` and `NativeOwnershipDecision` are projections of already
verified ownership receipts. A native request, response, query, or checksum can
never create an abort or commit decision. The neutral ownership service remains
the only source of ownership truth.

Native v1 requires the decision request's `request_digest` to repeat the frozen
prepare-intent projection; it is not the abort/commit receipt digest. The exact
decision log position is checked against the separately verified ownership
receipt, and the mapped neutral thaw/close retains that receipt's full digest as
cross-issuer causal evidence.

## Canonical JSON Lines

Each retained exchange contains the exact request line and exact response line,
including one trailing `LF`. Lines containing `CR`, embedded line terminators,
trailing bytes, unknown fields, duplicate fields, or more than 65,536 bytes are
rejected. The line body must equal the compact serialization of the strict
native v1 structure in declared field order.

For a new nonzero request ID:

1. `request_sha256` is SHA-256 of the canonical request body without `LF`.
2. `payload_sha256` is SHA-256 of the canonical tagged payload.
3. `receipt_sha256` is SHA-256 of the canonical receipt input in this order:
   schema, sequence, kind, request SHA-256, optional parent SHA-256, payload
   SHA-256, authentication-boundary label, and payload.
4. Successful receipt sequences are contiguous from one. The parent is the
   immediately preceding successful native receipt.
5. Error responses do not advance the sequence or parent chain.
6. Replaying the same request ID and canonical bytes must return the exact same
   response bytes. Reusing the ID with different bytes must return
   `request-id-conflict` without a receipt or state transition.

The decision log position must be strictly after the frozen intent position.
Within one transcript, a successful abort/thaw branch and a successful
commit/close branch are mutually exclusive. These checks constrain native
evidence; they do not decide ownership, which still comes only from the
separately verified typed ownership receipt.

Timeout, EOF, malformed JSON, a broken digest, a parent mismatch, or an
unrecognized value produces no neutral receipt. If the request may have been
written, the result is `OutcomeUnknown`; the source remains frozen until exact
replay or a chain-bound query resolves that request.

## Domain projections

Numerically equal values from different domains are never interchangeable. All
domain names are the exact ASCII strings in the machine contract.

For a neutral identity or digest projected into a native `u64`:

```text
material =
  "visa-nexus-handoff/nexus-native-v1/neutral-to-native/v1\0" ||
  u16be(domain_length) || domain_utf8 ||
  u32be(value_length) || value_bytes

native_u64 = u64be(first_8_bytes(SHA-256(material)))
```

For a native `u64` projected into a neutral 128-bit identity:

```text
material =
  "visa-nexus-handoff/nexus-native-v1/native-to-neutral/v1\0" ||
  u16be(domain_length) || domain_utf8 || u64be(native_value)

neutral_identity = first_16_bytes(SHA-256(material))
```

Zero inputs, zero projections, and collisions within one handoff mapping are
rejected. Adapters retain the explicit domain/value pairs so an independent
verifier can repeat the collision check.

## Context binding

The neutral domain-bindings digest is SHA-256 over the following values, in
order, as unsigned big-endian `u64` values after the ASCII domain prefix
`visa-nexus-handoff/nexus-native-v1/context/v1\0`:

```text
registry_instance
boot_incarnation
scope_id
scope_generation
authority_epoch
binding_epoch
frozen_scope_revision
freeze_generation
native_cohort_digest
native_classification_digest
```

The initialize receipt and freeze receipt must agree on boot, scope, generation,
authority, and binding context. A changed process, boot incarnation, registry,
or scope lineage is not a rebind under native v1; it fails closed.
`frozen_scope_revision` may be zero for a newly created empty scope; the other
identity and generation members remain nonzero, and later progress may not
regress below the frozen revision.

Progress retains the frozen binding epoch. `frozen` and `aborted` retain the
frozen authority epoch; `closing`, `retained`, and `closed` carry its checked
successor. Scope revision never moves backward and advances after commit. Each
status also has a strict readiness, native-effect, publication, and terminal
manifest shape.

The native cohort, classification, and terminal-manifest values are finite
`u64` bindings. They are never widened or relabeled as neutral cryptographic
digests. The neutral cohort digest, classification root, counts, and terminal
effect-manifest digest are recomputed from the retained mapped neutral effect
manifest. Both the native value and recomputed neutral digest remain in mapping
evidence.

## Readiness and status

Native freeze readiness maps as follows:

| Native | Neutral result |
| --- | --- |
| `ready-to-commit` | `NexusFreezeReceipt(ReadyToCommit)` |
| `needs-abort` | blocked freeze |
| `publication-pending` | blocked freeze |
| `blocked-retained` | blocked freeze |

The ready result is only a candidate projection. It is valid only when the
independently reconstructed neutral manifest and counts also permit commit and
the exact prepare-intent receipt has been verified. Unknown readiness fails
closed.

Native handoff status maps as follows:

| Native | Neutral result |
| --- | --- |
| `frozen` | query observation only |
| `aborted` | query observation only; it does not replace a mapped thaw receipt |
| `closing` | candidate closure progress, requiring the exact verified commit and neutral manifest |
| `retained` | unsupported recovery obligation; no neutral receipt |
| `closed` | candidate closure, requiring zero live/pending effects and a recomputed neutral terminal manifest |

A query is never an authority receipt. A `closed` observation alone cannot mint
closure; the verifier must accept the exact successful `close-step` receipt and
its complete native parent chain, then combine it with the separately verified
commit and recomputed neutral manifest.

## Unsupported capabilities

Native v1 has no rebind command and its in-memory Registry does not survive peer
process replacement. Therefore `frozen-service-crash-rebind`, although still one
of the 16 normative neutral cases, is explicitly unsupported by this mapping.
The adapter remains unqualified, retains the unknown freeze obligation, and
requires a new handoff rather than fabricating continuity across processes.
`AdmissionThawed.source_recovery_required=true` is therefore an unsupported
rebind obligation and cannot emit a neutral thaw receipt.

PID, the currently hard-coded boot incarnation, registry instance, and even a
replayed initialize receipt do not prove that two transcripts came from one
process lifetime. Cross-transcript continuity requires a separately pinned
transport/process lifetime. Native-v1 wire values alone always fail that check
closed, including when a restarted process reuses the same numeric values.

Native v1 can report `retained`, but it does not expose the blocker manifest and
recovery operation needed to derive a neutral `RetainedTombstoneReceipt` and a
later fresh closure. The one
`supplemental-postcommit-retained-tombstone` scenario remains a non-normative
reference extension. A native retained result keeps destination activation
blocked and emits no neutral authority receipt. Once retained is observed, this
native-v1 mapping cannot later promote a `closed` response into neutral closure;
the unsupported recovery obligation stays latched.

The registry population remains exactly 16 normative cases plus one
supplemental case. Unsupported capability declarations reduce adapter
qualification; they never delete, rename, or silently pass a case.

## Claim boundary

Passing this contract's parser and transcript verifier establishes only that a
native-v1 exchange and its neutral projection obey the frozen mapping. It does
not establish Nexus Registry correctness, process authenticity, a clean exact
source revision, ownership-log non-equivocation, production adapter execution,
host-reboot recovery, cross-host transport, cryptographic authenticity,
freshness, rollback resistance, or confidentiality.
