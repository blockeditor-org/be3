# Numbers are written in the fewest fixed bytes, not as varints

The layout of be-wasm-schema's bytes (its crate docs have the rules):

- a field whose id is below 16 and which has no flag has a key of one byte;
- a length or a count takes one byte up to 252, and else a byte that says whether two, four or
  eight follow;
- a field's integer is written in the fewest of 1, 2, 4, 8 or 16 bytes that hold it, and the wire
  type in its key says how many. In a list, integers keep their type's width, so a list of them
  is encoded and decoded as one copy;
- a value encoded alone is field 1 of a message.

## Measured

On the frames an Android phone session sent and drew (47.4 MB) and on real documents (4.46 MB),
against the layout before (keys of one byte only for ids 0 and 1, lengths of 4 bytes, integers
of their type's width), in percent of its size. Compressed is each document by itself.

| layout | frames | documents | documents, zstd | documents, LZ4 |
|---|---|---|---|---|
| keys of one byte | 96.9 | 97.5 | 99.3 | 99.9 |
| and short lengths | 88.9 | 87.6 | 100.6 | 97.0 |
| and varints | 88.3 | 87.7 | 104.0 | 97.9 |
| **and the fewest fixed bytes** | **87.4** | **87.6** | **100.6** | **97.0** |

All documents in one zstd stream: 108.8 with varints, 102.4 with the fewest fixed bytes.

Sizes, and times to encode and decode in µs (the middle of three runs) of a prototype of each:

| value | before | varints | the fewest fixed bytes |
|---|---|---|---|
| a canvas of 10,000 items | 1,792 KB, 5,114 / 11,115 | 4,499 / 9,994 | 1,311 KB, 4,371 / 10,007 |
| a database of 10,000 rows | 1,839 KB, 2,331 / 6,544 | 3,144 / 7,627 | 1,399 KB, 1,913 / 7,345 |
| 10,000 edits | 1,739 KB, 2,903 / 8,806 | 3,049 / 9,206 | 1,010 KB, 2,445 / 8,897 |
| a frame of 2,000 draws | 307 KB, 426 / 1,294 | 380 / 1,038 | 209 KB, 363 / 1,053 |

As built, against the layout before: the canvas 4,356 / 8,376 (4,956 / 10,574 before), the
database 2,334 / 5,663 (2,288 / 6,154), the edits 2,849 / 6,429 (2,818 / 10,338), the frame
424 / 811 (426 / 1,278). One edit went from 93 to 56 bytes.

The bytes are a small part of what decoding costs. Of the canvas's 1.3 MB, all of it is stepped
over in 0.33 ms, and a reader written by hand that refuses all that `decode` does takes 0.82 ms;
the same values without ids take 0.65 ms, and in postcard 1.85. The rest is how the derive builds
the values.

## Why

- Varints are no smaller, and compress worse, as they spread a number over bits that line up with
  nothing. They encode slower: up to 1.6 times in a database, whose rows are mostly numbers and
  short strings.
- The wire type was there already, to say how a reader skips a value, so a narrow integer costs
  no byte that says its width.
- `MAX_DEPTH` stays 128. A wasm guest's stack of 1 MiB holds 1,024 levels of a type of 21 fields
  (encoded, decoded and walked) and not 2,048.

## Rejected

- **Zigzag for signed integers.** Sign extension gives a small negative number as few bytes, and
  decodes with the instruction a cast compiles to. An `i64` read as a `u64` misreads a negative
  number either way, so neither may become the other in a frozen type (`compatible`).
- **Narrow integers in lists.** Each item would need its width, and the copy would be gone.
- **Narrow floats.** Few are exactly representable in half the width, and each would have to be
  tried.
- **Fields by position**: each value still needs its wire type so that a reader can skip it, a field
  left out would cost a byte, and ids stay in `schema.lock` regardless.
- **A table of offsets**, to reach an item without reading those before it: stepping over 10,000
  items takes 0.04 ms, and the table would add 3 % to the size.
- **Aligned values**, to read them in place: reading them costs next to nothing as it is, and the
  padding would be sealed and sent.
