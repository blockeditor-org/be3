# Type modules keep `similar` for line merges

be-block-model finds where two lists or texts differ with the `similar` crate, which every type
module links. It stays: the user decided in November 2026 not to replace it. Only be-lib-diff
calls it, for the merges and for the text editors alike, so its time is bounded in one place.

## Why

Replacing it means writing the line diff `merge_lines` needs (Myers over slices): a design
change to the merge, not a split, worth it only if it measurably shrank the modules. `similar`
was about 190 KB of a dev checklist module, and a release build drops most of that.

## Rejected

- A line diff of our own in place of `similar`, to shrink type modules.
