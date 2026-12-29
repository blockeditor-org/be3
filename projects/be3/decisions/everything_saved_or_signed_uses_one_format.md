# Everything saved or signed uses one format

Everything be3 saves or signs, and the content of every message it sends, is encoded with
`projects/be3/crates/be-wasm-schema`, unless there is a specific reason it cannot be, written here.
"Moving it gains nothing" is not one. What has not moved yet is in
projects/be3/plans/unified_serialization.md.

What is encoded otherwise, and why:

- **Source people write** (an app's `manifest.json`) is text, so it can be edited and compared. It is
  compiled to the format before anything ships or runs it.
- **An agent's credentials** (`BE3_AGENT_CREDENTIALS`) are JSON, which people paste into other systems'
  settings. Their fields are only added, never renamed.
- **Formats others define**: passkeys (webauthn-rs's own record too), sign-in providers, push services, and the files an import or
  export is of (Markdown, CSV, PNG).
- **Inputs to cryptographic functions**: key derivation labels and inputs, nonces, counters, associated
  data, and the leaves and nodes of a signed log's hash tree. They are arguments, never read back.
- **The envelope of sealed bytes**: a marker of the scheme, a nonce and the ciphertext, which is no value.
- **What is read by place in a large file**: search segments, whose blocks are read by range.
- **What only the build that wrote it reads, or a tool shows**: V8's compiled code, the program
  archive, `build-info.json`, a backup's list of uploaded objects.
- **SQLite's columns**, which grow by its own rules (projects/be3/guides/frozen_formats.md).
- **The length between messages of a stream or an HTTP body.** It is never saved, and tells where a
  message ends, which the message itself does not.

## Why

- A format defined by hand or by position cannot grow. An access log entry in
  postcard could not gain a field, and a `.block` file written by hand was refused in any other version, so
  freezing either would have frozen it as it was.
- One set of rules says what may change in a frozen type, and one test checks it.
- After a freeze, moving a signed format would make every saved signature worthless.

## Signed bytes

This replaces an earlier decision that signed bytes keep encodings of their own (postcard or a
concatenation, each after a domain such as `be3.access.v1`), as each was already unambiguous. That did
not weigh that they cannot grow.

- **One enum holds everything any be3 signing key signs** (an account's, an invitation's, a share
  link's), a variant for each kind, and signing takes only it. Two structs can encode to the same bytes, so the variant's id does what a domain did. An
  id is never given again (`schema.lock`), and one is assigned on main only: a preview build's
  signature must not mean something else later.
- **A statement that travels whole is checked over the bytes received** (access log entries, name
  cards, the endorsements a record carries), which are kept beside its signature, never over a value decoded and encoded again: a build
  that skips a field it does not know would encode other bytes and refuse a good signature. Hashes
  are of those bytes too. The verifier then compares the block, organization, signer and previous
  entry it names with those it expects.
- **A statement its verifier makes again** from what it already holds (escrow epochs, authorship, log
  heads and entries) keeps its shape for good: a new field is a new variant. Each
  names the organization as well as the block, as block ids are unique only within one. None holds
  a type that may gain a field, such as an identity's keys: an older build would make other bytes.
- **An access log's entry that a build cannot read stops it there** (an unknown kind, value or
  critical field). Skipping it is unsafe, as it may be the one that removes somebody. Keys already held
  still read; the device seals, grants, rotates and signs nothing on that log, and says that it needs an
  update, not that the log is forged. The server refuses to append what it cannot read. A field that
  limits a grant is `#[schema(critical)]`.
- **A kept log is not read again.** A device goes on from the logs it checked before, so a build that
  starts to act on a field older ones skipped must check its kept logs from their roots once.

## Rejected

- Hand-written domains ahead of the format's bytes: every signer has to remember its own.
- Big-endian keys for the refs database's rows, so they sort: its rows are loaded into maps, and none
  are read in order. A key's first field is the block where its rows are looked up by block, by the
  encoding of that field. A number that must be read by range is a column.
- JSON written from a type's descriptor (`be-wasm-schema-json`), so one type is both saved and edited:
  only two things used it. A manifest is source, with types of its own, and a standalone beui
  program's preferences are data.
