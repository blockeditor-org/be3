# Compressing the server connection

Depends on: none.

Set aside until the user picks it up.

Stored content is compressed before it is sealed
(projects/be3/decisions/chunks_are_packed_with_zstd_before_they_are_sealed.md). What crosses the
server connection beside it is not: edits, presence and answers, each too small to compress alone.

- **One streaming compressor per connection**, keeping its context across messages. Measure it on
  real traffic first: what is sealed on its own (an edit's payload, metadata, a journal's entries)
  does not compress, so only the frames around it gain, or edits sealed several at a time.
- **Not host↔guest frames or other local IPC**, where a copy is cheaper than compressing.
- What no compressor finds is arithmetic: sorted ids, offsets and times shrink most by delta
  encoding, which could be a per-field option of the format (`#[schema(delta)]`) if they show up.
