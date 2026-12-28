# The kinds of a saved part are closed

`PartRef` (be-lib-parts), which a commit's manifest and the nodes beneath it name each saved part by,
is `#[schema(closed)]`: `Chunk`, `Chunks` and `Node`, for good. Once it is frozen, another way to lay
a block's parts out is a new field of `Manifest`, marked `#[schema(critical)]`, which a build that does
not know it refuses the commit for, as a newer build's.

A saved part's hash is also what keeps its objects: whatever walks a tree of parts (reading it, sealing
it again under another key, listing what a commit holds so the rest can be deleted) must reach each
object under it. How a chunk's bytes are packed and sealed needs no new kind, as each sealed object's
header says it and one that is not known is `StoreError::Newer`.

Rejected:

- **A case for the kinds a build does not know** (`Other(UnknownVariant)`). Each of those walks would
  have to refuse a block that holds one. One that forgot to would take the objects under it for
  unused and delete them while the block still needs them.
- **`#[schema(grows)]`**, by which what holds the value keeps it unread. A manifest and a node keep no
  such value, and would have the same walks to guard.
