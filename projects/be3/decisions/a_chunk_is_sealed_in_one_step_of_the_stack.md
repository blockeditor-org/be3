# A chunk is sealed in one step of the stack, of at most 4 MiB

be-block-store's chunker (`ChunkerConfig`) cuts content at content-defined boundaries into
chunks of at most 4 MiB, and the stack's instance reads or seals at most one chunk a step. Data
with few boundaries (zeros) always reaches the maximum, which takes about 450 ms a step in a
debug build. The maximum stays, and a chunk is sealed within one step.

## Why

- A step that seals at most a chunk is what keeps a file of any size from holding the stack's
  instance longer than a chunk does (`a_large_file_dropped_on_a_canvas_streams_in_steps_no_longer_than_a_small_ones`):
  the bound is per chunk, not per file, and a release build takes a fraction of the debug time.
- Chunk boundaries decide deduplication across versions and blocks: a smaller maximum cuts
  data with few boundaries into more, smaller chunks, each an object to seal, upload, count
  and keep, for every large file, to shorten a step only for data that has few boundaries.
- Sealing one chunk across steps would make a chunk's seal a state the stack keeps between
  steps, resumed and given up with the file, which every path that seals (a drop, a pick, a
  replica's put) would carry.

## Rejected

- A maximum of 1 MiB: four times the objects for data with few boundaries, for steps a quarter
  as long only in debug builds.
- Sealing a chunk across steps, for the reasons above.
