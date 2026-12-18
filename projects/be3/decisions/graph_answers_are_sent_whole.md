# A graph query's answer is sent whole

The host answers a `BlockQuery` with every block it finds, again after each change, and be-sdk's
graph (`GraphState::set_result`) compares the new answer with the last by id, once, so each
reader hears only the blocks that changed (projects/be3/plans/file_tree_rows_by_key.md). The app protocol
does not send what changed in an answer instead.

## Why

Deltas would cut the decode and the comparison, but they change the app protocol and both
hosts' graph serving, for a cost that is O(n) once per change in the graph. The cost that
mattered was O(n) in every reader with far more work per row, and keyed readers removed it: a
rename in file-tree went from 12.9–13.8 ms of CPU a key to 5.3–6.4 ms in be-host (release, 66
rows).

## Rejected

- **Listing deltas in the protocol** (the host sending what changed in a query's answer): what
  is left of a change's cost in file-tree is decoding every `BlockInfo` of the answer
  (`BlockInfo` deserialize, `set_result`, `announce`), which grows with the rows. Revisit if a
  measurement at a realistic workspace size shows that share matters.
