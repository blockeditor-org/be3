# Replacing a frozen type

Depends on: none. projects/be3/plans/one_file_type.md is its first user.

A frozen type changes only by adding to it. When that is no longer enough, a new type takes its place
and every build goes on reading the old one's blocks
(projects/be3/decisions/a_replaced_type_is_read_as_its_successor.md). This builds the means, for any type.

## The design

- **A successor names what it replaces**, in its `be_block_types!` entry: each old content type with a
  decoder from its stored form to the successor's content and starting metadata. The manifest lists the
  old ids too (`replaces`), as the stack needs them before a module runs; a be-tool-cli test holds the
  two in step. An id has one successor, and the chain from it ends.
- **A decoder is pure.** Every device gets the same content and metadata from the same commit, or merges
  break: no clock, randomness, setting, device or network. It takes a `Stored`, which for a type that
  loads its first part holds that alone, and hands the other parts back as `Part::Reused`.
- **The manifest of a commit says which form it is in** (`Manifest::content_type`). The server's row, and
  a local account's, keep the id the block was made with for good: the server has no operation that
  changes it and needs none. What a build saves is in the successor's form, under its id.
- **The stack speaks of the successor alone.** One function (`successor_of`) is asked where an id comes
  in: a summary, a listing, a manifest, `Artifact::source_type`, a `.block` file. Apps, search, `be` and
  `be sync` never see an old id, and nothing makes a block of one.
- **Content goes to a module with the id of its form**, each side of a merge with its own, so a merge of
  an old base with new sides decodes each and merges the successor's content. So do `describe`,
  `to-file`, `search-text` and the others that are handed content.
- **Reading writes nothing.** The next save a person's edit makes is in the new form; a viewer, a
  revision and a block nobody edits stay as they are.
- **Starting metadata** is what the old content said and the new one does not. It shows while the block is
  in its old form, and the first save in the new one defines each key the block does not define already.
- **Chains.** A successor replaced in its turn is decoded through each step, so no decoder is rewritten.
- **The old type is read-only code**: its frozen structs, `schema.lock`, `schema.frozen` and decoder stay,
  in the successor's types crate. Its editing, merging, undo and manifest entry go.
- **The journal of an old block** is of other formats, so its entries are dropped as at any such update
  (projects/be3/guides/frozen_formats.md, "What is not frozen").

What no such function can do (a block that becomes several, a choice that is the person's) needs a
migration someone starts. Nothing needs one: don't build it here.

## Steps

1. **Every place that compares or hands on a content type, listed and settled**: which mean the block's,
   which a commit's form. Known: `revisions.rs` refuses a revision whose type is not its block's;
   `version/writing.rs`, `peer.rs` (`write_content_kept` with a manifest's type) and `peer/reseal.rs` write
   a form under the id it had, where resealing keeps the old form and its id. A block file's blocks
   have a type each, and so have a repository's trees.
2. **`replaces`, `successor_of` and the decoders**, through the type module's protocol
   (projects/be3/guides/type_modules.md), with two types in be-sdk-type-testing, one that loads whole
   and one that loads its first part, each with a successor.
   Depends on: step 1.

   Tests, on those: an old block is opened, edited, saved, and its old revision shown and restored; a
   viewer's stays as it is; two devices edit one offline and merge, from an old base and with one
   side in the old form; its parts are reused; metadata a person defined is not written over; a
   chain of two; export, import, copy, `be sync`, version control, search and an artifact's source; an
   account on the device alone.
3. **The guides.** "Replacing a frozen type" in projects/be3/guides/frozen_formats.md and
   projects/be3/guides/adding_a_block.md.
   Depends on: step 2.
