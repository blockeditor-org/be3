# Content types and the model

Part of the block stack (projects/be3/guides/the_new_block_stack.md). To add a type, start
with projects/be3/guides/adding_a_block.md; this is what is underneath it. Types run in type
modules (projects/be3/guides/type_modules.md).

## The content traits

A block's content opts into traits in `be-block-content`: `BlockContent` (durable
bytes, the references they declare, a name, its searchable text for the search
index: projects/be3/guides/type_modules.md, "The protocol"), `LiveEdit` (what a session
carries: `apply`, `apply_beneath`, `absorb_operation`, `child_operations`), `Merge`
(three-way merge, required for offline editing), `MergeParts` (the same merge
over parts, for a type that loads only its first part) and `Undo` (client-local
steps).

Content is a whole state that anyone with Edit may rewrite. Records that only
grow, each its author's (chat's messages, comments), go in the block's signed
log instead (`type-info.log`, `LogFold`; projects/be3/guides/type_modules.md, "Signed
logs"; projects/be3/decisions/a_blocks_records_that_only_grow_are_a_signed_log.md).

A type whose content may hold a key, token or password says `BlockContent::HOLDS_SECRETS`
(`Root::HOLDS_SECRETS` for a `Document`), so no app given it is recorded from then on
(projects/be3/guides/apps/runtime.md, Recording a guest).

Undo emits inverse operations rather than rewinding state: `Undo::step` is
taken from the state before an operation, and `revert`/`reapply` produce
operations against the state as it is *now*, so an undo leaves alone what
someone else changed since.

`references` is what the peer records for a commit. A text's are the blocks its
links name, whichever organization a link says: a block that came from another one
(an account attached) keeps its id, and no text is rewritten. The text editor shows a
link that names another organization as its block where that is here, and as the plain
link otherwise. The URL format (`be_block_content::block_url`,
`<base>#block/<organization>/<block>`) is stored in text and so is read
forever: a reference is found by its fragment alone, whatever host precedes it.
A type whose references live in its content (block URLs in text, entities on a
canvas) takes `ChildChange::Replace` and rewrites them, so unlinking a reference
works whether an editor has the block open or not; no editor answers it
(projects/be3/guides/adding_a_block.md, 6). `block_url::block_id_ranges` finds the ids to
rewrite.

### Parts

`BlockContent::parts` returns the stored form as a tree of `Part`s
(be-lib-parts): new bytes, a `Reused` part the content was loaded
from or last saved as, or a `Node` of child parts. The leaves in order are
`encode()` exactly, so everything that reads bytes (`decode`, merge, type
modules, export) is unaffected; parts only decide what a save seals and
uploads. Each `Bytes` leaf is sealed on its own (split by the chunker only
past its minimum, 256 KiB by default) and each `Node` becomes a node of the
manifest tree (projects/be3/guides/blocks/server.md), so an edit costs the changed leaf and
the nodes above it. `from_stored(&Stored)` decodes and keeps the `PartRef` of
each `LoadedPart` it may hand back as `Reused`; the tree it gets has the shape
the content wrote, a leaf the vault split over chunks still being one part.
After a save, `saved(&[SavedPart])` hands it what each part of the tree it
returned was saved as, in pre-order (`Part::saved_as`, which reads the commit's
outline): content that keeps those refs too sends only what changed since its
last save, not since it loaded. Keep a node's children to dozens, choose parts from the content alone (every
replica must choose the same ones), and leave reuse to parts whose bytes did
not change. The default is one leaf of `encode()`. Peer-level `save` and
`open` use parts. A type module's replica sends its parts' shape with the
bytes (`written.parts`, `be_lib_parts::written_shape` and
`written_parts`), a `Reused` part by its ref alone, as an editor hands the host
content (`WrittenContent`), and `publish` answers what
each was saved as (`publication.saved`), which the replica hands its content.

A `Node` also lists the blocks its own bytes reference (`Part::Node {
references }`, read back as `LoadedPart::references`). A commit references
`references` and then every node's references in tree order, so content
that keeps references per part reports only the rest from `references`,
and a part it reuses keeps its references without being read or encoded.

A type whose `BlockContent::LOADS` is `Loads::FirstPart` loads only the root's
first part (a file's header): `from_stored` gets a `Stored` whose `bytes` hold
that part (`Stored::holds` says which parts it has), `parts` hands the others
back as `Reused`, and `encode` gives only the loaded bytes, which is what its
replica's editors are sent. Its stored form read whole must still decode to
the content (a file's and an index's do), since Duplicate, export, `be` transfer, version control
and revision restore copy a block through its bytes; only
`from_stored`, `parts` and `MergeParts` carry the parts themselves. Its editors read the rest by range
(projects/be3/guides/blocks/apps.md, "Reading a range"), except a reused part the content
holds anyway (`reused_bytes`, projects/be3/guides/type_modules.md, "Parts named by hash"). Such
a type merges outside a session by parts if it implements `MergeParts`
(projects/be3/guides/type_modules.md, "Merging by parts"), and otherwise as whole bytes.

## Documents: `be_block_model`

Almost every type is a `Document<R>`: structs deriving `be_block_model::Model`
with a `Root` naming the content type. The derive supplies merge, rebase and
undo; `Document<R>` implements the traits in `be-block-content` (`model.rs`), so it is
registered with `undo` in `be_block_types!`. Content that does not fit can
implement the traits by hand (blobs, below); content that is a document but
needs traits of its own (a signed log's `LogFold`, `Unread`) wraps one and
forwards them to it (`ChatContent` in `projects/be3/crates/be-type-chat`).

`Document::root` builds every item of every list (some 10 to 20 ms for 10,000 table rows or
canvas items), so what makes an edit takes the document and reads only what it touches: a
field (`field`), an item (`read`, or `read_alone` for one that holds more of its own kind), a list's
order (`ids`), the objects of a kind that reference a block, at any depth (`referencing`), or a few
fields of each item (`fields_in`). `Root`'s methods take the
document for the same reason.

A field is a **register** (any `Schema` value, set whole; setting it on both
sides offline conflicts), `Count`, `Grid<T>` (cells for pixels, kept and
saved in tiles of 64×64, blank ones not at all; bounds are part of the value), `List<T>` of `Model` objects, `Map<K, V>` (each key a
register), `Latest<T>`/`LatestMap<K, V>` (the highest `Stamp` wins: never
conflict, never undo; `next(time, origin)` stamps past what it replaces, so a
slow clock still overwrites what it read; view state uses them), `Text`,
`RichText` (text plus marks, `be_lib_sequence::marks`) or `Series<T>` (an
append-friendly list of registers stored like a `Vec<T>`, so a register can
become a series without losing data). A `Stamp` orders by time, then
origin, so the last write wins. For a number, `Count` adds what each side
adds; for a value, `LatestMap`.

How the model works:

- **A table of objects with ids.** Every object in a `List` has an `ObjectId`,
  and edits name the object, not a position: an edit to an object that moved
  still lands on it. `move_into` carries an object and its subtree to another
  list of the same kind; into another kind it does nothing, since saving would
  retype it. `move_range` moves several objects shown one after another in a
  list (and what was removed from between them) behind an anchor in one
  change; it is refused once someone put another object between them or moved
  one away.
- **A value that belongs to the list.** A register that means something only in the list the
  object is in, such as a position within what holds it, is a `Placed<T>` field, saved as a `T`
  is. `set_in_list` names the list it was made for and is refused once the object is in
  another. A move to another list gives the value there (`move_into(…).placing(FIELD, &value)`)
  and is refused without; both land or neither. A move within a list gives none. What is `Placed` is decided before the type
  is frozen, as a move names all such fields: later no field becomes one and none is added. A merge takes the value from a side that has the
  object in the list the merge has it in, and brings a removed holder back where the object has no
  other list with a value for it.
- **Removing what holds its own kind** (`Document::removal`; `Change::remove` is for any other)
  names what it holds of its kind, however deep, and is refused if someone put more in it
  meanwhile: nothing goes that the remover did not see. So is the undo of its insert. Undoing a
  removal puts back what is not in the document again already.
- **Edits.** The derive gives each field a constant (`CalendarEvent::TITLE`)
  that builds `Change`s: `set`, `add`, `put`, `insert`, `move_into`,
  `move_range`, `Change::remove`, `Document::removal`. Types wrap these in helpers that write only fields that
  changed.
- **Nothing to rebase.** Edits address objects by id and anchor inserts to a
  sibling. A list is a `Sequence` of ids (`Items`) remembering each object's
  slot; an insert takes the next offset of the client that made it
  (`local_client`), so every replica gives it the same slot. A removed object
  leaves a tombstone and reuses its slot if it comes back. What names it by its id stays as it is:
  a database's rows keep their cells of a removed column, which undoing the removal needs.
- **Session state.** Tombstones and text positions are never saved. The lease
  holder keeps them in the journal's base with each seal
  (`LiveEdit::session_state`), so a replica opening on the journal adopts them,
  and they go when the session ends. Loading needs none to agree: every replica
  gives loaded content the same positions (all from client `LOADED` at offsets
  `0..len`, list slots in stored order) and ids, so replicas that load the same
  commit apply the same order without them.
- **Derived ids.** Anything two peers may create at once for the same purpose
  (a canvas component for a schema) takes an id
  derived from what it is for, so the second insert is refused and its edits
  land on the first. What may be gone and still be named elsewhere has a random id instead (a
  database's row), or something new would be taken for it.
- **Offline merge** (`Document::merge`) matches objects by id across the three
  versions and merges each field on its own; list order merges like
  `merge_slices` once moved items are taken out and put back after their
  sibling. A `List` field marked `#[model(merge_appends)]`
  instead merges published first: theirs (the published head, in every merge
  a replica or `be sync` makes) keeps its order, and the items only ours added
  go after all of it in our order, so what others have seen stays put and two
  runs written offline never interleave. You delete what you saw: deleting what the other side edited deletes
  it and counts a conflict; what the other side moved or inserted into a
  removed container survives (back where it came from) and counts a conflict.
  Texts, rich texts and series merge into ours: ours is spliced where the
  merge differs from it (be-block-model's `spliced`), so what both share keeps
  its identities in ours and an edit made on ours still lands on the merge,
  which a session relies on as its holder merges (projects/be3/guides/type_modules.md). What
  the merge inserts it names under a client derived from its sides, so two
  merges made apart name theirs apart.
- **Undo** (`Document::step`) records an undo and redo change per change, taken
  before the edit. Register undo is conditional (`Change::SetIf`,
  `Change::PutIf`), which is how undo leaves other people's edits alone; a
  move's undo is unconditional; `Change::RemoveIf` removes only what still
  holds what the remover expected. A grid paint is conditional per cell.
- **Whole states as changes.** `Document::changes_to(&new)` gives the changes
  that make a document into another, objects matched by id (inserted, removed,
  moved into order, each other field set, added to, put, stamped, painted or
  spliced), so a state edited as a whole travels as an ordinary edit, undone
  as one step. It names only the positions the document it is called on holds,
  and matches a rich text's marks by what they format. A state read as bytes
  names fresh positions of its own, so an edit made to one (`base` changed into
  `wanted`) is carried into the live document first with
  `Document::merged_toward(base, live, wanted)`, `wanted` winning wherever both
  changed the same thing. Texts merge by line: lines each side changed of its own
  all stand, and each cluster of lines both changed merges a character at a time,
  both kept where both only added at one place. A rich text merges by line the
  same way but takes `wanted`'s lines where both changed them, and never refuses.
  A latest map's keys whose value `wanted` changed hold its value, whatever the
  stamps; a series is `wanted`'s unless both only appended. The merge is refused,
  with why, where `wanted` changed an object removed meanwhile or a cluster of
  lines both changed is past `CHARACTER_MERGE_BYTES`. Then `live.changes_to` the
  merge gives the edit. That is one splice per region where a text differs
  (regions fewer than 8 items apart joined), so what lies between them is left
  as it is.

Examples worth reading for identity: video (attached clips are objects in the
clip's list, so cycles are refused by the model; `VideoProject::edit_for`
turns commands into edits) and the canvas (projects/be3/guides/canvas.md). The checklist (`projects/be3/crates/be-type-checklist`) is the type to
copy.

## Sequences

`Text`, `RichText`, `Series` and `List` sit on `be_lib_sequence::Sequence`
(design choices: `projects/be3/decisions/sequence_*`, `projects/be3/decisions/text_*`).

- A position (`Pos`) is `(client, offset)`: each client appends everything it
  inserts to one buffer of its own, so offsets are unique without
  coordination. `ClientId` is per connection, so a reconnect starts a new
  buffer.
- The order is a list of fragments (slices of one client's buffer, visible or
  tombstone) in chunks with visible counts, plus an index from each fragment's
  first position to its chunk. Typing extends one fragment; fragments split by
  deletes are not rejoined until the session ends.
- A sequence just loaded holds its elements alone. The chunks and the index are
  worked out when something first asks for a position or edits it (`placed`), as
  most texts of a large document never are. Reading a sequence whole, its length
  and its next offset must not ask for them.
- `SeqOp` applies and reports the visible splices it made, so an editor gets
  exact ranges. `Delete` hides exactly the positions the deleter saw, so text
  inserted inside them concurrently survives; `Undelete` and `Swap` are the
  undos that restore original ids, so anchors keep working.
- **Text on the wire** carries positions only: the receiver fills visible bytes
  from its own copy, and an undelete carries the bytes it brings back. An
  offline merge of `Text` is a line diff3; for `RichText` a line is its bytes
  and formatting together, so formatting a line on one side and typing in it
  on the other conflicts. Marks have ids (a clock and the client); the later
  wins where they overlap; undoing a format removes that mark only.
- **Fuzzing.** `be_lib_sequence::fuzz::sequence` (feature `fuzzing`, libFuzzer
  target `projects/be3/crates/be-lib-sequence/fuzz/sequence.rs`) checks three clients
  against a naive model; `be_block_model::fuzz::lists`
  (`//projects/be3/crates/be-block-model:fuzz-lists`) does a board of columns and cards.
  `./scripts/buck run //:fuzz` runs every target until stopped; a crash becomes
  a test in `projects/be3/crates/be-lib-sequence/src/tests`.

## The stored form

A document's stored form is one be-wasm-schema value, a message of its root's fields by
the ids `schema.lock` gives them, holding nothing a session needs: a `Model` is
a `Schema` type (`#[schema(frozen)]` or `#[schema(unfrozen)]`), encoded through
its tree. An object in a `List` holds its id as the list's item's first field
(one stored without an id, or with a repeated one, gets an id derived from its
place and index, so every replica agrees on it). A register is any type that is
`Schema`; its bytes are what registers hold in memory (`Encoded`, in place when
they are few, without an allocation) and what `set` sends. A
register enum is `#[schema(grows)]`, or `#[schema(closed)]` when it can never gain
a variant ("How a build reads what another wrote", below). A `Text` is stored as its
bytes and reloads as fresh `LOADED` items, so a sequence `Pos` kept beyond its
session means only a byte offset.

`Document::to_bytes` writes that message split into a tree of `DocumentPart`s,
each about 16–64 KiB (`projects/be3/crates/be-block-model/src/parts.rs`): the
root part, then each part it names with its own parts after it. `from_bytes`
finds each part where it sits, checks it hashes to its name, and joins them back
(`be_block_model::read_stored` does that alone, for `be_wasm_schema::dump_as`
and tools that show a document). Where a value moved into parts of its own, a
`Wire::Parts` value names them by the SHA-256 of their bytes: a list object
larger than a part, a list split across parts, or bytes and packed numbers split
(or an index level, past 64 parts). Lists larger than a part split after items
whose key hashes below a threshold (an object's or map entry's key is its id,
any other item's its encoding), as a prolly tree does; bytes (`Text`,
`RichText`) split by content-defined chunking. How many items a
part aims for is a power of two, so items a little smaller can double a part's size.
Encoding is
deterministic, kept data included (its fields are written in the order of their
ids), so editing, inserting or removing a list object changes one part plus the
parts on its path to the root, moving one changes two, and typing in a large
`Text` changes one. `document-bench` (be-block-model's example) measures sizes,
times and what an edit rewrites.

`Document`'s `BlockContent::parts` saves each part with children or block
references as a `Node` of its own bytes and then its children, listing the
blocks its own bytes reference (`DocumentPart::references`), and any other as
`Bytes`. `from_stored` maps each loaded part's hash to its `PartRef`, and
`saved` each part a save wrote (keeping only the loaded parts the save reused),
so a part whose hash didn't change goes back as `Reused` with everything under
it, references included: typing into a text of a megabyte saves about one
part. `references` still lists every block reference too
(`Document::block_refs`), since describing a block for the graph mirror reads
only `references`; the commit lists each once.

Whatever a document can be made to hold loads again. An edit comes from a peer, so
each replica refuses, by its bytes alone (`stored::sound_change`), one that holds a
value saving expects never to see: not one well-formed field, `Wire::Parts`, or
messages and lists nested past 32 levels, which no register's type may be. Objects
nest at most 30 deep: an insert or a move past that is refused, and what a merge or
`Document::new` nests deeper is put behind the nearest object of its kind above it, with its
`Placed` values as they were.
Loading refuses the same, and a field, key or item's id given twice.

A type's format changes however it needs to until it is frozen, and then only by adding to it
(projects/be3/guides/frozen_formats.md). How a build reads what another wrote:

- **Adding is free**: a missing property reads as its default, and so does a
  missing field of a struct held in a register: its type's default, or its own
  `#[schema(default = ...)]`. A register's `Default` must be what a missing
  register reads as, which a debug build checks.
- **Unknown data is kept** on its object (`Object::kept`) and written back, so
  an older build never drops what a newer one wrote. An undecodable register
  reads as its default and keeps its bytes until it is written over, the same whether
  a document was loaded with it or an edit set it. `Misread` says why it does not read:
  one a newer version made locks its object, which then takes no change
  (`Object::is_locked`); a damaged one locks nothing, and any change of it writes over
  it, which undone goes back to the default. It is damaged only if no build whose types
  are `be_wasm_schema::compatible` with this one's could have written it
  (`Error::is_newer`): a wider number is a newer version's. A `Map`'s entry is kept so
  too, for itself (`Map::misread`): the other entries stay as editable as they were. A
  child that leaves takes what is damaged and names it alone along
  (`Document::drop_naming`), and stays where something this build does not read names it
  after that. A `Series`, a `Latest` and a `LatestMap` drop what they cannot read. A
  block with such a register has a bar above it that says so (`Document::misread`); one
  with but an unread entry has none, as the entry says it where it is shown.
- **A name for what builds may learn more of**, such as a text's language, is stored as a name
  and not an enum: a build that does not know it takes a plain reading and keeps it. A text's
  (`be_type_text::TextLanguage`) is the extension its file had, so names are never compared to ask
  whether two texts are in one language: whoever reads them maps the aliases (`yml` and `yaml`).
  A peer wrote the bytes, so what a stored value may be holds as it is read too, with the bytes
  left alone: a name out of bounds reads as plain text, a width as the nearest there is.
- **An enum that may gain variants** is `#[schema(grows)]`, and so is every frozen
  struct that holds one, so that nothing holds it but what keeps its bytes: a
  register or a `Map`'s value. The derives refuse it anywhere else in a frozen type,
  and in the `Series`, `Latest`, `LatestMap`, map keys and `Blob` header of any type, frozen or not. An enum that
  no later version can add to (ascending or descending) is `#[schema(closed)]`.
- **An app shows what it cannot read** in the words of `be_block_content::unread`,
  and offers no edit of what is locked, nor a copy, which would lack it: a `Model`
  learns why its object does not read whole by a `#[schema(unknown)]` field of type
  `Option<Misread>`.
- **A grid** takes at most 64 MiB of cells; an edit that makes a larger one is refused.
- **`#[schema(critical)]`** fields: an older build that does not know a critical
  field set away from its default locks that object (`Document::is_locked`) but
  can still move or remove it whole.
- **An edit** a build does not know locks the block for it (projects/be3/guides/blocks/client.md,
  "Incompatible entries").
- **Block references** stored as `BlockRef` (or a `Uuid` with
  `#[schema(with = BlockRef)]`) have a wire type of their own, so
  `Document::block_refs` finds them even inside unknown properties.

A block whose content no longer reads says so (projects/be3/guides/blocks/host.md,
"Blocks saved by another build"). Freezing a type
(`#[schema(frozen)]` on its root and all it holds) is projects/be3/guides/frozen_formats.md.

## Files: `Blob<K>`

A small header plus a payload that can be megabytes: `Blob<K>` for any
`BlobKind` (`ImageContent`, `AudioContent`, `PdfContent`,
`GameModuleContent`). It saves its header and payload as two parts and keeps
the payload's ref when loaded, so a rename uploads only the header. Its
replicas load only the header (`Loads::FirstPart`): the payload stays in the
store (`Blob::is_loaded`, `payload_length`), and an editor reads it with
`ContentProjection::payload`, a signal that reads it by range with each
snapshot and holds it. Its stored form is a message of exactly two fields, the header and the
payload, and its first part all that comes before the payload
(`be_wasm_schema::encode_head`, which the search index uses too), so a reader that loaded it reads the
payload by range (`Blob::payload_range`, `Peer::read_span`). Whatever is added to a file goes in its
header: a third field would come after the payload. Its only live edit is
`BlobOp::SetHeader`, and an offline merge takes whichever side changed. The
payload never travels as an operation (session frames are at most 8 MB): it
arrives as a commit, as its block is made or replaced (`write-content`) (projects/be3/guides/blocks/host.md).
The header is a `Schema` type, whose descriptor is the blob's schema.

## Testing a type

Helpers in `projects/be3/crates/be-block-content/src/tests/` and `projects/be3/crates/be-block/src/tests/`, the model in
`projects/be3/crates/be-block-model/src/tests/`. An editor's tests use
`be_sdk_test::BeuiTest`, whose `ContentStore` hosts every block through one
in-process `be_sdk_type_guest::Module` (`hold::<C>` registers a type it does
not know), plays the host's side of `be3:app/blocks` over be-wasm-ops as a
`BlockStore` for be-sdk-app-host's dispatcher (`be-sdk-test/src/link.rs`), and uses the test's frame clock. `edit` and
`apply_elsewhere` are another participant's edits, `set_peers` and
`receive_from_peer` its presence and messages, `keep_history::<C>` turns on
undo, and `store()` hands a fixture the same store.
