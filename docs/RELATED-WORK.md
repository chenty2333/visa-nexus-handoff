# Related-Work Boundary

Prepared ownership, write-ahead decisions, fencing, retries, and recovery are
established ideas. The research claim cannot be that this artifact invented a
prepared state or two-phase commit.

Any paper based on this work must compare at least:

- two-phase commit, presumed-abort/presumed-commit recovery, and blocking under
  coordinator or participant failure;
- atomic RPC and exactly-once/RIFL-style operation identity;
- leases, fencing tokens, Chubby-style stale-client exclusion, and durable
  ownership logs;
- VM/process migration transactions, QEMU blockers, post-copy/pre-copy source
  commit boundaries, and external-resource handling;
- confidential migration and attestation state transfer;
- durable workflow effect journals and idempotency; and
- capability derivation/revocation and kernel-enforced causal cleanup.

The candidate contribution is narrower: an explicit refinement between a
portable semantic handoff, one durable ownership decision, and kernel-enforced
descendant-effect closure, with an evidence bundle capable of falsifying stale
or incomplete compositions.
