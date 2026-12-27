# Chunks are packed with zstd before they are sealed

`be_block_store::Vault` packs each chunk of content with zstd, level 1, no dictionary, before it
seals it, and seals the chunk as it is when that is no smaller. A byte in the seal's header says
which (`be_block_store`'s packing.rs). Nothing else sealed is packed: nodes, commits, metadata,
journals and single edits are small, and mostly ids and hashes, which do not shrink.

## Why

Sealed bytes do not compress, so whatever is to shrink has to before. Measured in December 2026 on
content split into parts as documents are, each part packed alone, as a share of its size
(the texts are our own guides; the canvas and the database are generated, with random ids):

| | LZ4 | zstd 1 | zstd 3 | zstd 3, dictionary |
|---|---|---|---|---|
| texts of 1 KB | 81% | 59% | 59% | 53% |
| text of 1 MB | 63% | 44% | 42% | 41% |
| canvas of 10,000 items | 73% | 64% | 63% | 62% |
| database of 10,000 rows | 37% | 31% | 29% | 29% |
| edits sealed one by one | 100% | 100% | 100% | 100% |
| a JPEG | 99% | 100% | 100% | 100% |

Fewer bytes to encrypt and hash pay for packing in wasm, where the stack runs. Milliseconds to
write (pack, seal, hash) and to read (hash, open, unpack), release, in our V8:

| | as it is | LZ4 | zstd 1 | zstd 3 |
|---|---|---|---|---|
| text of 1 MB | 9.8 / 6.9 | 10.0 / 4.8 | 9.7 / 4.9 | 11.0 / 4.9 |
| canvas | 12.6 / 8.8 | 11.6 / 6.8 | 13.2 / 7.9 | 15.1 / 7.8 |
| database | 15.0 / 10.5 | 7.7 / 4.3 | 8.6 / 4.9 | 9.6 / 4.9 |

A megabyte that does not shrink costs little: packing 1 MiB of random bytes took 0.14 ms beside
the 9.1 ms to seal and hash it, and a JPEG of 75 KB 0.12 beside 0.63 (wasm in Node's V8). It is
sealed as it is, so reading it costs nothing more.

- **The mark is authenticated, and the nonce is derived from it and from the packed bytes.** One
  derived from the content instead would encrypt two different packings of it under one nonce.
- **What names a chunk says how long it is** (`ChunkRef::length`), so a chunk is unpacked into
  exactly that many bytes, at most the longest a chunk may be, and anything else is refused. zstd
  itself reads several frames, or one with a long window, so a packed chunk is held to one frame
  with no dictionary and a window of at most 4 MiB, which every device reads alike.
- **The level and zstd's version are pinned for deduplication alone.** Any zstd reads what another
  packed, but content packed to other bytes is sealed as a new object. zstd 1.5.7 and 1.6.0,
  native and in wasm, packed the same texts to the same bytes. Tests hold both to recorded ones.
- It came before storage is frozen, since adding it later would have to ship twice, first builds
  that read it and then ones that write it, and would leave what was saved before unpacked.
- **What a mark allows is fixed.** Whatever 0 and 1 do not allow today (a chunk longer than 4 MiB,
  a dictionary, a longer window, several frames) needs a new mark. An older build calls a mark it
  does not know a newer build's and leaves the block alone; the same thing under an old mark is
  damage to it, and a block the device holds as its own is reset for that.

## Sizes that leak

Accepted, and nothing is built against it: it needs the server, which could more easily serve a
client that reads everything.

Packing before sealing makes a sealed chunk's size depend on how well its content packs (the CRIME
and BREACH attacks): someone who can put chosen text into the same chunk as a secret, and learn the
sealed size each time, can confirm guesses about the secret. Whoever holds the block's key gains
nothing from it. Who puts text beside what they cannot read, while be-server sees every sealed size:

- **A Join member of a hosted block** (projects/be3/guides/blocks/hosted.md). An operator who joins
  (share links grant Join) could confirm guesses at an exam's hidden answers, say.
- **Someone who may edit one block shared with them out of a workspace.** The workspace's search
  index (projects/be3/guides/blocks/host.md, "Search") holds the words of every block under its
  root, and its parts are chunks too: their words are sorted into the same dictionary as those of
  blocks they cannot read.

Each guess needs a fresh seal, for the index a round of indexing, the signal is noisy within a chunk
of 16 KiB or more, and values shorter than the compressor's shortest match (3 to 4 bytes, as most
numbers are) barely leak at all. Rounding sealed sizes up to buckets would not stop it, as the
attacker chooses its input's length; sealing such chunks as they are (mark 0) would, and any build
could start to, as every build reads it. For the index that is not cheap: one of 2.5 MB of our own
guides, in blocks of up to 4 KB, takes 1.23 MB packed and 1.75 as it is when indexed at once, and
1.83 against 2.82 indexed 20 blocks at a time. Every writer of a part, and sealing one again under
a new key, would also have to be told what the part is of.

## Rejected

- LZ4: a little faster, but text takes up to 45% more.
- zstd's level 3: 1 to 4% smaller, for about 35% more time packing.
- A dictionary: it helps texts of about 1 KB, little or nothing else, and would have to be kept
  forever.
- ruzstd, zstd in Rust: four times slower to unpack in wasm, and it packs worse and slower. The
  stack's instance links C already, SQLite's.
