# Everything saved or signed uses one format

Everything be3 saves or signs, and the content of every message it sends, is encoded with
`projects/be3/crates/be-wasm-schema`, unless there is a specific reason it cannot be, written here.
"Moving it gains nothing" is not one. What has not moved yet is in
projects/be3/plans/unified_serialization.md.

What is encoded otherwise, and why:

- **Source people write** (an app's `manifest.json`) is text, so it can be edited and compared. It is
  compiled to the format before anything ships or runs it.
- **Formats others define**: passkeys, sign-in providers, push services, and the files an import or
  export is of (Markdown, CSV, PNG).
- **Inputs to cryptographic functions**: key derivation labels and inputs, nonces, counters. They are
  arguments, never read back.
- **The length between messages of a stream or an HTTP body.** It is never saved, and tells where a
  message ends, which the message itself does not.

## Why

- A format defined by hand or by position cannot grow. An access log entry (postcard) cannot gain a
  field, and a `.block` file of any other version is refused, so freezing either would freeze it as it is.
- One set of rules says what may change in a frozen type, and one test checks it.
- After a freeze, moving a signed format would make every saved signature worthless.

## Signed bytes

This replaces an earlier decision that signed bytes keep encodings of their own (postcard or a
concatenation, each after a domain such as `be3.access.v1`), as each was already unambiguous. That did
not weigh that they cannot grow.

- **One enum holds everything an account's key signs**, a variant for each kind, and signing takes
  only it. Two structs can encode to the same bytes, so the variant's id does what a domain did. An
  id is never given again (`schema.lock`).
- **A signature is checked over the bytes received**, which travel and are kept beside it, never over
  a value decoded and encoded again: a build that skips a field it does not know would encode other
  bytes and refuse a good signature. Hashes are of those bytes too.
- **An access rule a build does not know is refused, not skipped.** A field that limits a grant is
  `#[schema(critical)]`, and a record of an unknown kind never grants anything.

## Rejected

- Hand-written domains ahead of the format's bytes: every signer has to remember its own.
- Big-endian keys for the refs database's rows, so they sort: its rows are loaded into maps, and none
  are read by range. A number that must be read by range is a column.
- JSON written from a type's descriptor (`be-wasm-schema-json`), so one type is both saved and edited:
  only two things used it. A manifest is source, with types of its own, and a standalone beui
  program's preferences are data.
