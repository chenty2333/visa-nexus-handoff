# Pinned Nexus effect-peer producer captures

These TSV files contain request bytes, one literal tab, and response bytes from a locally built
`nexus-effect-peer` process at Nexus revision
`a8c73f2f889825efa58e1fc43d9178ca06017882` (source tree
`0c0dc4f370d76a9ad0c87fe2141d74ac7de5316c`, effect-peer tree
`ddc462b4bd4ce80267c66bebeede14faf40d2da5`). They were captured on 2026-07-18
from the clean pinned Nexus worktree used for the native-v1 refinement review.

The checked-in files are byte-for-byte prefixes of two independent process sessions, ending at
the response that demonstrates the behavior under test:

- `nexus-effect-peer-a8c73f2-prepare-replay.tsv` shows that Prepare is idempotent when the same
  active selector is submitted under a new request ID.
- `nexus-effect-peer-a8c73f2-close-authority.tsv` shows that the first commit CloseStep advances
  authority epoch 7 to 8, while a repeated CloseStep and later query continue to report 8.

The integration test pins each capture's SHA-256, checks the mapping's exact source revision and
tree, consumes the raw frames through the public transcript API, and supplies the expected
external ownership bindings. It does not copy the Nexus registry, ledger, or state machine.

These captures are producer/consumer regression evidence, not process authentication, canonical
corpus recomputation, live upstream execution by the ordinary neutral gate, adapter qualification,
or a neutral ownership receipt.
