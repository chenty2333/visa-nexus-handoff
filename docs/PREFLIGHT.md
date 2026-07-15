# Joint Handoff Preflight

Status: accepted boundary for neutral Stage 0.

## Kill Conditions

Stop the composition rather than weaken it if any implementation requires:

```text
copy or maintain another side's ownership ledger                 => stop
thaw without a durable exact OwnershipAbortReceipt               => stop
activate before exact effect closure and vISA source fence       => stop
irreversibly discard uncommitted work before ownership commit   => stop
claim rollback safety without a non-equivocating freshness root  => stop
```

No timeout, coordinator lease expiry, local cache entry, negative lookup, or
missing acknowledgement substitutes for an authoritative ownership decision.

## Question

Given a non-equivocating ownership log and fail-closed recovery, can portable
handoff and kernel-enforced effect closure preserve one execution authority and
the exact frozen effect cohort under crash, retry, reordering, duplicate
delivery, and lost acknowledgements without serializing native device state?

The hypothesis is falsified by any accepted trace with:

- dual execution authority;
- an untracked publication after freeze;
- source thaw without exact abort evidence;
- destination activation before source closure;
- conflicting abort and commit decisions;
- commit through an unresolved pre-commit blocker; or
- a pre-commit abort that cannot resume or retry the exact source-local
  uncommitted work frozen for that handoff; or
- stale issuer, handoff, lease, scope, registry, freeze, destination, or parent
  receipt lineage accepted with side effects.

## Stage Boundary

This repository can close neutral Stage 0 without an unfinished Nexus adapter
because its state machine is implementation-neutral. Later adapters must emit
the same abstract events and discharge the obligations in `REFINEMENT.md`.
Passing the abstract artifact is necessary but not sufficient for the broader
vISA Feature 009 exit claim.
