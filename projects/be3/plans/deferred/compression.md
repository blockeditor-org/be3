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

## Sizes that leak, set aside

Every block's content is compressed, hosted ones included; nothing is built against the following,
which the user judged theoretical: it needs a malicious server, which could more easily serve a
client that reads everything.

Compressing before sealing makes a sealed chunk's size depend on how well its content compresses
(the CRIME and BREACH attacks): someone who can put chosen text into the same compressed unit as
a secret, and see the sealed size each time, can confirm guesses about the secret. Whoever holds
a block's key gains nothing from it, but a Join member of a hosted block (projects/be3/guides/blocks/hosted.md)
puts text into a block it cannot read, and be-server sees every sealed size; an operator who
joins (share links grant Join) could confirm guesses at an exam's hidden answers, say. It needs
a fresh seal per guess, the signal is noisy within a 16–64 KiB part, and values shorter than the
compressor's shortest match (3–4 bytes, as most numbers stored fixed-width are) barely leak at
all. Rounding sealed sizes up to buckets would not stop it, as the attacker chooses its input's
length; not compressing hosted blocks would.
