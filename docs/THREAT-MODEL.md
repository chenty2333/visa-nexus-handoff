# Threat Model

## Protected Properties

The bounded model protects:

```text
AtMostOneExecutionAuthority
NoPostFreezeUntrackedEffect
UnknownDecisionImpliesRemainFrozen
AbortImpliesNoDestinationAuthority
CommitImpliesSourceCannotPublish
ActivationImpliesSourceClosure
PreparedBindsFreezeAndDestination
NoCommitWithBlocker
SingleDecision
RetainedClosureKeepsDestinationInactive
```

Receipt mismatch rejection is failure-atomic. Classification counts are not
proof; the immutable cohort identity is the source of recomputation.

## In Scope

- coordinator, source service, and destination service process crash/restart;
- acknowledgement loss, message duplication, delay, and reorder;
- two destinations contending for one source ownership epoch;
- stale or substituted receipt lineage;
- effect publication racing the freeze gate;
- abort racing commit at the authoritative decision service;
- a destination/preparation failure after freezing source-local uncommitted
  work, followed by authoritative abort, thaw, and exact work retry;
- unresolved pre-commit tombstones; and
- retained post-commit closure that keeps destination authority inactive.

## Trusted

- one durable, linearizable, non-equivocating ownership log that is not rolled
  back;
- native receipt authentication at each issuer-specific pinned verifier;
- a fail-closed local freeze projection for the modeled process-crash boundary;
- the vISA reducer/admission logic and Nexus effect gate once separately
  refined; and
- SHA-256 collision resistance for artifact identity.

Cryptographic authenticity is idealized in Stage 0. The Rust oracle verifies
typed lineage and generation, not signatures or KMS policy.

## Out of Scope

- hostile storage rollback or a forked ownership/KMS signer;
- host reboot and permanent source-host loss;
- Byzantine kernels, ownership services, providers, or verifiers;
- real cross-host transport, TEE, KMS, secure channel, side-channel, and DoS
  properties;
- arbitrary devices or provider-internal recovery; and
- production liveness under permanent partition.

## Rollback Counterexample

The counterexample model deliberately enables authority-log rollback:

```text
PreparedFrozen -> AbortReceipt -> Thaw -> source state advances
-> ownership history rolls back to PreparedFrozen
-> CommitReceipt -> source close -> destination activates old snapshot
```

Both terminal receipts may be authentic. The stale destination state still
violates `NoForkedAuthorityHistory`. This demonstrates why receipt signatures,
nonces, and monotonic counters do not by themselves establish freshness.
