# An editor's range of a stored part is read through its type module

An editor reads a range of its block's stored form a piece at a time (be-sdk's `read_range`,
`READ_PIECE`, 1 MiB). Where the range falls in a part the replica reuses rather than holds,
the type module asks the stack for the part (`Effect::ReadPart`), takes each piece in
(`RangeRead::fill` clones it) and hands it to the editor. The stack does not answer the
editor's range itself.

## Why

- Only the replica knows what the editor sees: its visible content is the stored form with the
  edits it has not saved laid over it, and which bytes of a range come from a stored part and
  which from those edits changes with every edit. The stack would need that layout handed to
  it for every read, which is the replica's to keep.
- What passing it through the module costs is a piece, bounded by `READ_PIECE` whatever the
  file's size: a copy of 1 MiB at most in the module's memory, let go once the editor takes it.

## Rejected

- The stack answering an editor's range of a stored part directly, with the replica naming
  which parts back which ranges: a second path for reads beside the replica's, and a layout to
  keep in step with every unsaved edit, to save one bounded copy.
