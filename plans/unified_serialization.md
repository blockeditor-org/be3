# One serialization format, ready to freeze

Depends on: none. Step 8 depends on plans/host_as_platform_adapter.md, step 5 (the block stack
as an instance the root guest spawns), which redraws the hops ops take.

be3 encodes what it saves and sends in several ways, each defined in its own place: WIT
records over postcard (every protocol), `be_block_model` documents as CBOR keyed by name,
registers as serde in CBOR, bincode (be-lib-remap, tabletop), and postcard rows in be-server.
WIT's `with` maps records onto hand-written Rust types whose field order must match by hand,
and a byte field travels as one run only where someone remembered `serde_bytes` (be-block-protocol's
`PushMessage.sealed` did not).

Nothing is frozen and nothing will be when this lands (guides/frozen_formats.md): builds still
refuse each other unless their build ids match. The goal is that freezing later only adds a
marker, with every rule an older build relies on already in place.

## Built: the prototype

`crates/be-wasm-schema` (the format and `#[derive(Schema)]`), `crates/be-wasm-schema-derive` and
`crates/be-wasm-schema-lock` (the lockfile), in the be-wasm family so be-wasm-ops can use them.
Nothing uses them yet. A review found what had to change before anything depends on it; what
became permanent at the first freeze is done, the rest is below.

- **The wire.** A key is a varint of `id << 6 | no_copy << 5 | critical << 4 | wire`, with
  sixteen wire types, six spare: nothing (a unit variant, or a message whose fields are all left
  out), 1, 2, 4, 8 and 16 bytes, a block reference (16 bytes), and, after a 4-byte length,
  bytes, a message, a list (its items' wire type and count first) or packed numbers (their type
  first). So a value can be walked without its schema (`references`, `dump`), and lists of
  numbers say what they hold.
- **Fast one copy.** Numbers fixed-width little-endian, decoding from any narrower width of
  their signedness, so widening a field reads old data and an older build refuses wider data
  rather than misreading it. Packed numbers encode and decode as one copy of their memory;
  `Vec<u8>` and the like are bytes. A newtype's or a pointer's list is its field's (packed,
  bytes or items). Lengths a fixed 4 bytes, set once the contents are written,
  so `encoded_len` is known before writing.
- **Evolving.** Fields by id, each skippable; a missing field decodes as its type's default or
  its own `#[schema(default = ...)]`; `#[schema(unknown)]` keeps unknown fields (one pointer
  when there are none) or variants and writes them back. `#[schema(critical)]`: a reader that
  does not know the member refuses the value; `#[schema(no_copy)]`: it may read past it but never
  writes it back. `Kept<T>` holds a value's bytes and decodes them on demand, so a value an older
  build cannot read fails only whoever asks for it.
- **Canonical.** Fields by id, defaults left out, map entries and set elements sorted by their
  encoded bytes whatever holds them, NaN one bit pattern; `decode_canonical` refuses any other
  bytes.
- **Safe on untrusted input.** `MAX_DEPTH` in encoding as in decoding, an error rather than a
  panic past 4 GiB, a list's count checked against its bytes, an allocation budget per decode,
  and errors that carry the path of fields they were found under. A fuzz target
  (`:fuzz-decode`) and a deterministic test drive decoding arbitrary bytes and reading back
  values built from them.
- **Types.** Generics, one lifetime, `Uuid`, `u128`, sets, tuples, `Arc` and `Rc`, `Duration`,
  `NonZero*`, `Cow`; `usize` and `isize` refused.
- **Types.** Also `Box<str>`, `Box<[T]>` (and `Arc`, `Rc`), and a foreign type through another
  (`#[schema(with = Via)]`, the `Via` trait), which also writes a `usize` as a `u32` or `u64`,
  refusing what does not fit.
- **Enums are open by default**, since hosts, apps and servers ship separately: the derive
  refuses an enum with neither a `#[schema(unknown)]` case nor `#[schema(closed)]`.
- **Ids.** Every type is `#[schema(frozen)]` or `#[schema(unfrozen)]`, and a frozen type
  holds only frozen types, which the compiler checks (`Encode::FROZEN`) across crates.
  `schema.lock` holds the ids and names of every type's members, frozen or not, so members
  reorder freely, updated incrementally. For a frozen entry it refuses only what concerns names:
  unfreezing, removing the type, a retired name given again, and removing or renaming a member
  without a hand edit of the lockfile (writing `retired`, or renaming it). A field added after
  freezing must decode when missing, which the derive checks at compile time. buck passes every
  crate's `schema.lock` and `schema.frozen` to its compiles (buck/cargo/defs.bzl), the derive
  numbers by the lockfile as verify will, and be-tool-fix-rust-source rewrites it as one of
  verify's autofixes (`schema_locks.rs`), failing on what a frozen entry refuses and on a record
  in `schema.frozen` of no frozen type.
- **Descriptors and golden bytes** (step 1, done). Every `Encode` gives a structural descriptor
  (`describe`, `Descriptor`): numbers, text, lists, options, maps, ... as shapes, and structs,
  enums and newtypes by module path (with their type arguments' shapes), defined once, so a type
  alias, another crate's type, a macro's type and a hand-written impl are all seen through. A
  frozen type's descriptor and golden bytes (its `examples`, encoded: one per variant, generated
  from the members' examples) are recorded in its crate's `schema.frozen` (a struct variant as
  `Enum#Variant`, which no type's path can be), and the derive adds
  a test per frozen type without type parameters (a generic one is checked through the frozen
  types that hold it) that refuses, by rule (`compatible`), what older builds could not read or
  would misread: a retype other than the safe ones (a number widened within its signedness,
  except as a set's items, a list's items that are not packed, or the outermost value, which is
  read with no key, so its wire type never changes, and a frozen newtype of a number never
  widens; a newtype for its field, text as bytes, an
  array as a list, a unit variant become a struct variant), a change of `critical`, `no_copy`,
  a default or the default variant,
  an open enum closed or a closed one grown, a struct no longer keeping unknown fields, a member
  added that does not decode when missing, and a member retired that does not decode when
  missing in the older build; golden bytes that no longer decode, or, while the descriptor is
  unchanged, encode again as other bytes (the only check of a hand-written impl). A compatible
  change fails it too, printing the record to put in its place, with the golden bytes before
  kept as `older`, so each change to a frozen type is seen and recorded, and the descriptor it
  froze with kept as `first` (with the path it had then), which every later build is checked
  against too. First and last do not prove every pair compatible: data written by a version in
  between is never checked against a later build directly, only as far as the rules are
  transitive, which nothing proves yet; checking each recorded descriptor would. A retired member
  keeps its type in the record, and decoding skips its id (a retired variant is kept as unknown,
  or refused by a closed enum), so data written before it was retired reads even when it was
  `critical`. Every change the rules allow is tested by decoding older bytes as the new type.
  `dump_as` dumps bytes named by a type's descriptor.
- **What an older build refuses.** A widened number or a unit variant become a struct variant
  is readable by newer builds only: an older build given the new value refuses the whole value
  it is in (`Wire` mismatch), not just the field, unless it is held in a `Kept<T>`. So a widening
  or a struct variant written by a newer build fails an older one that reads it back, which is
  what refusing rather than misreading means; types read by builds of both ages hold such
  fields as `Kept<T>` or wait to write them until older builds are gone.

## Steps

1. **Descriptors and golden bytes**: built, above.
2. **Saved data.** Move registers, commits, manifests, metadata and be-server's rows onto
   `Schema`, and `be_block_model`'s stored form onto its encoding. Signed bytes keep their own
   encodings (decisions/signed_bytes_keep_their_own_encodings.md). Moved so far: the heads the
   account's block keeps (be-block-client's `SharedHead`), and share links: what one hands, sealed
   for its opener, and what the account's block keeps of one (`Handed`, `KeptShare`); what an
   account pins for an organization (`Pinned`, with be-block-protocol's `EscrowKey`), the
   contact links its block keeps (`KeptLink`, writing the protocol's WIT-defined `LinkKind` as
   `KeptKind` until the protocol moves), what a notification seals (`Notification`), and contacts: the card a link seals (be-block-keys'
   `ContactCard`, with its keys `RecoveryPublic` and `SigningPublic`) and what the account's
   block keeps of one (`OwnContact`, `KeptContact`). Those also still in be-host-stack's serde
   state keep serde beside `Schema` until it moves; the signed `NameCard` stays postcard. And what pairing devices send each other
   (`PairingMessage`), an open enum, as devices may run different builds. A
   moved type inside a row still on serde travels as its bytes (be-block-client's refs.rs
   `schema_bytes`). An imported log entry (`ExportedEntry::sealed`) stays postcard: its hash is
   what its importer signs.

   The refs database (be-block-client's refs.rs) moves table by table, each row its version
   byte then be-wasm-schema's bytes (`schema_row`, `decode_schema`) where the rest are still
   serde (`row`). Moved: the signers, let-go blocks, heads, contacts and their names, unmade
   blocks, awaited lowerings, open edits (one row per kept edit, `Table::OpenEdit`, and the
   kept edits themselves, `KeptEdit`, open, refused whole when one is a later build's), edits set
   aside, announcements, kept logs with be-block-keys' `Checked` (signed steps kept as their
   own postcard bytes), log heads, places and forks, refused entries, redactions, name cards and
   replaced commits. The tables whose values are WIT protocol types stay on serde and move with
   step 5, which defines those types in Rust: `Session` (`OrganizationRole`, `ServerAccount`),
   `Summary` (`BlockSummary`), `Key` and `Wrap` (`KeyRow`, `WrappedKey`), `Outbox` and `Unsent`
   (refs' `Op`, holding `JournalSeal`, `KeySet` and `ErrorCode`), `Listing` and `ListingEntry`
   (keyed by `Listing`), `LogEntry` (`LogEntry`), the journal rows (`JournalHead`,
   `JournalEntry`) and `Unsure` (the protocol's `Op`). No `with` mirror or bindgen support is
   added for them, as step 5 replaces both.

   What the model needs, which is more than a move:
   - **Block references** as `Reference`, so `references` finds them in data a newer build
     wrote, for the graph and reclamation.
   - **Parts**: today's CBOR tags (`PART(hash)`, `SPLICE([...])`, UUID tag 37) become a design
     on the wire types, a spare one if a part reference needs its own, and splitting a list
     across parts reckons with fixed 4-byte lengths. The 16–64 KiB thresholds are measured in
     CBOR bytes today; measure them again.
   - **What an unknown critical field locks** (decided): in the model it locks one object, which
     can still be moved or removed; here `NotUnderstood` fails the decode. So objects and
     registers are held as `Kept<T>`, which fails only whoever asks for the value, and also
     gives "an undecodable register keeps its bytes".
   - **Collaboration**: an older peer receiving an edit it does not know keeps it in the
     journal and relays it without applying it, and locks the document; relays forwarding
     payloads unopened (step 8) treat the key's flags as opaque.
   - **Marks' values** (decided): be-lib-sequence's marks.rs already holds a designed value,
     `enum Value { Bool, Int, Text }`, not a `serde_json::Value`, so it becomes an open
     `Schema` enum, and the format gets no dynamic value.
   - About 170 `usize` fields in serialized types, each made `u32` or `u64`, or written as one
     with `#[schema(with = u32)]` where the code indexes with it, and 18 hand-written serde
     impls (`Hash`, `BlockRef`, `Marks`, `Sequence`, `BlockMetadata`, ...), each with a
     descriptor and examples.
   - Retire `Kind::registers_accept_missing_fields` and `schema::freeze`/`check_frozen` for
     the lockfile and frozen records, and `read_stored` and other CBOR dumps for `dump_as`.
   - **JSON-edited types** (decided): JSON stays for files people edit, and a type both saved
     and edited as JSON gets a JSON text encoding of its descriptor from `Schema`, so one derive
     covers both (field names from the descriptor, variants by name, unknown fields kept), not
     a second derive. Until that is built, such types stay on serde.
3. **Migrations.** A breaking change to a frozen type, made with code: on the member,
   `#[schema(migrate(from = PersonV1, with = person_from_v1))]`. The lockfile retires the old id,
   keeping its type, and gives the new type a new id, which is must-understand; a frozen retype is
   refused unless it migrates. Decoding takes the new id, else decodes the old as `PersonV1` and
   runs the function; encoding writes only the new. `PersonV1` stays, frozen, which the lockfile
   already guarantees (a frozen type is never removed) and the attribute names. Ids are the
   versions, so no version number travels. `be_block_model`'s
   `#[model(format = N, migrate = path)]` becomes this, migrating the document's root.
4. **Protocols are defined in Rust** (decisions/wit_describes_the_wasm_boundary_and_rust_the_frames.md):
   an `#[interface]` attribute macro over traits takes over from be-wasm-ops-bindgen for our own
   protocols, generating what it generates now (the guest's `Pending` and `Stream` calls, the
   `Guest` traits for exports, the host's `embed::Call`), with each method's id and its
   arguments' and results' ids in the lockfile, so an argument list grows as a record does. The
   descriptors (step 1) give the description of the protocols for other languages, and the
   types the macro makes are numbered through them, not through source verify parses. WIT stays
   only for the wasm boundary (plans/a_component_model_boundary.md).

   What it keeps from WIT, so the protocols stay describable in any language and close to the
   component model:
   - **async funcs, `Stream<T>` and `Future<T>`** as WASI 0.3 has them, as arguments as well
     as results (a stream the caller feeds), back-pressured as the kernel's are;
   - **resources** with constructors, methods and a destructor, owned (`Document`) or borrowed
     for the call (`&Document`), dropping an owned one ending it as canceling an op does;
   - **a closed set of value types**: records, variants, enums, `Option`, `Result<T, E>`, lists,
     maps, sets and `flags` (named bits that can grow), adding `Result` and a `flags` derive to
     be-wasm-schema;
   - **worlds**: what each kind of guest imports and exports, named;
   - **`@since` and `@unstable`** as `#[since(..)]` and `#[unstable(..)]`, recorded in the
     lockfile, for the version negotiation step 9 builds and for parts freezing leaves out;
   - **names independent of Rust**, derived from identifiers by fixed rules, for the generated
     description;
   - **shared ids in one place**, as `be3:shared` is.

   Built so far: `Result` in be-wasm-schema, be-wasm-ops' `wire::Schema` encoding (a value's
   be-wasm-schema bytes inside today's postcard frames), and `#[interface]` (be-wasm-interface,
   re-exported as `be_wasm_ops::interface`) on a module: its traits are the interface's
   functions and `#[resource]` traits its resources, and it generates `guest`, `embed::Call`,
   `METHODS` and each method's arguments as a `Schema` struct. Method ids are
   `interface << 16 | member`: the interface's from the repository's `interfaces.lock`, which
   numbers every interface of every crate by `package/interface` (the root's `:interfaces`
   autofix writes it, as a package's `:fix` writes its own lockfile), so interfaces of any
   crates served on one channel never share an id, and one not numbered yet has a
   provisional id from its name's hash; the member's from its crate's lockfile (`interface
   <name>`, and an entry per arguments' struct). Converted: be-wasm-capabilities-api (`net`,
   `timers`). Exports are built. Still to build: `Future<T>`, worlds, `#[since]` and `#[unstable]`, and a descriptor of each
   interface recorded for other languages.

   And what the bindgen does today: latest-value `*-watch`es, a dropped `Reply` answering
   `Unanswered`, one `Complete` per op, children canceled with their parent, and `secret`
   arguments zeroed once decoded, including what `Unknown` and `Kept` copy of them, and the
   input a borrowed decode read them from.

   A connection frames a call's arguments in one buffer sized up front and zeroes them once
   copied there; encoding grows its buffers by zeroing the ones it leaves; a guest's executor,
   the hosts and the transports into a guest's memory zero each frame they took in; and an
   answer's bytes (`ZeroedBytes`, which `make-secret`'s secrets travel in) are zeroed wherever
   they drop, an answer to a call already dropped among them. Still a later pass: the bytes a
   caller encoded its arguments into before handing them over; a frame once sent, and the
   buffers of transports that are not into a guest's memory (a socket's, the sandbox's); the
   keys of a map, which encoding writes apart to sort them; a stream's items on the side that
   yields them (`yield_item`'s copy into `Frame::Yield`, the copy an outlet's backlog keeps)
   and on the host that reads them (`Incoming::Yielded`, `net::Arrival::Item`), as no secret
   is streamed today; the value `Watch<Encoded>::set` replaces in be-sdk-api's `watch.rs`,
   dropped unzeroed; and what be-host's
   `root/block_stack.rs` makes a secret from before it is one: the recovery words it joins
   (a `Vec<String>`), the `format!("Bearer {token}")` of a new agent, and its
   `created.bundle`.
5. **Protocols moved.** Every interface in `be-sdk-api`, `be-sdk-type-api`, `be-wasm-root-api` and
   the server protocol rewritten from WIT to Rust (the shapes match one to one, so a one-time
   converter can do most of it), carried in the format in place of postcard. Method ids come from
   the lockfile, not hashes of names; the stack's types are used directly, so `with`,
   `encodings`, `lenient`, `inline` and `be_wasm_ops::wire`'s byte encodings go.
   Converted: `be3:stack` and `be3:root` (be-wasm-stack-api, be-wasm-root-api), the app
   protocol and the libraries' types it takes (be-sdk-api, be-lib-ui-keys,
   be-lib-ui-preferences, be-lib-ui-types, be-sdk-manifest) and `be3:block-type`
   (be-sdk-type-api), their enums closed for now (step 6 opens them); the ids `be3:shared`
   gives the protocols still in WIT are `be_wasm_ops::ids` in Rust. The server protocol is
   still WIT and postcard, its bindgen's `schema: true` deriving `Schema` on its types so
   `be3:block-type` takes them as they are.
   Rewrite the decisions that describe today's protocols when this lands:
   decisions/guest_calls_are_async_ops_except_local_ones.md (marked superseded),
   decisions/server_protocol_is_unversioned.md (postcard over ops frames) and
   decisions/app_libraries_are_coarse.md (postcard and serde in the base library, where
   be-wasm-schema takes their place).
   Reading in place (aligned views, as rkyv or
   Cap'n Proto do) stays possible later, since the format is ours; compression wins size back
   (plans/deferred/compression.md). The GPU is not in this plan: it is wasi:webgpu in the
   canonical ABI (plans/be3_gpu_is_wasi_webgpu.md, plans/a_component_model_boundary.md).
6. **Opening the protocols' enums.** Step 5 converts every enum closed, as WIT's were; this
   pass opens them (a `#[schema(unknown)] Other(UnknownVariant)` case), since hosts, apps,
   type modules and servers ship separately, and handles `Other` wherever one is matched:
   an unknown request is refused, an unknown event or key ignored, an unknown state shown as
   the nearest known one, never a panic. What opens: everything the host sends an app or a
   type module, and every request one makes; `Key`, since new keys appear; and every enum of
   `be3:stack` and `be3:root` (`SyncState`, `NewAccount`, `PanMode`, `Shown`, `ShownPreview`,
   `CoreCommand`; `PowerAction`, `Refusal`, `SetAside`, `CoreWait`, `OrganizationsListed`,
   `DiscardReason`, `InvitationState`, `MemberRole`, `ContactMismatch`, `ShareAccess`,
   `CoreSecret`, `CoreCommand`, `SecretCommand`, `FileDrag`), which nothing may rely on
   shipping as one build. What stays closed: small fixed sets, the modifier-like flags and
   be-lib-ui-types' geometry and IME enums. Commit c6d05b3a2 on claude/serialization-convert
   opened `be3:stack` and `be3:root` once, and was reverted until this pass.
7. **The rest.** bincode (tabletop) and remaining postcard. JSON for files people
   edit and tools' output stays.
8. **Transport.** Encode straight into a guest's memory (through `cabi_realloc`, sized by
   `encoded_len`), decode borrowed in the guest, and forward payloads unopened at hops that only
   relay; measure first which of these matter. The host never decodes in place from memory a
   guest can write while it reads.
9. **Freezing, when the user asks.** Before the first freeze, since each is permanent after it:
   - the outer message every top-level value (a stored document's root, a protocol message) is
     a field of, so a root can migrate as a field does, and which changes every top-level
     encoding;
   - fixed-width numbers against varints, measured on real documents and edit streams, with
     compression (plans/deferred/compression.md);
   - `MAX_DEPTH`, measured against how deep a wasm guest's stack can go (a list, a map entry
     and an `Option` each cost a level);
   - which frozen structs must keep unknown fields: required for stored and collaborative
     types, so an older build writing one back drops nothing.

   Then a handshake that negotiates versions in place of the build-id check, and
   guides/frozen_formats.md and AGENTS.md's principle updated.

## Decided

- **Ids of a frozen type can collide across branches** (decided: accepted): two branches that
  each add a field take the same id. Only builds of main write data that outlives them; a
  preview deployment or dev server that keeps data written by another branch may read it
  wrongly, and that data is thrown away. guides/frozen_formats.md says so.
- **Unfrozen types keep retired ids**, so their ids only grow (decided: expected).

## Still to do

- **Types keyed by module path.** The lockfile and frozen records key types by name, since the
  derive cannot know its type's module path (`module_path!` expands after it, and a source file
  does not show the inline modules around it), so two `Schema` types of one name in a crate are
  refused by be-tool-fix-rust-source (`schema_locks.rs`), even in modules of one file;
  descriptors key by path. The user prefers the module path: be-tool-fix-rust-source reads
  whole files, so it can work the path out from the file's place in the crate and the inline
  `mod`s around the type (a `#[path]` attribute aside). Done: the lockfile and frozen records
  key by module path, with a test of two same-named types in one crate. If that proves hard or
  makes the tool slow, keying by name is accepted and this item is dropped.
- **One-byte keys for small ids.** A key is a varint of `id << 6 | flags | wire`: the varint's
  first byte carries 7 bits, and the two flags and the 4-bit wire type take 6 of them, so only
  ids 0 and 1 fit in one byte and every other field's key takes two (ids up to 255). Protobuf
  keeps 3 bits for the wire type, so ids 1 to 15 take one byte. Done: the key layout reworked
  so the common small ids take one byte (fewer bits for flags that are rarely set, such as an
  escape form for `no_copy` and `critical`, or fewer wire types), with its size measured on the
  stored and wire forms before and after.
  Considered and set aside: fields by position, no id on the wire (`[25, 50, nothing, 30]`).
  Each value still needs its wire type so a reader can skip what it does not know, so a slot
  costs a byte either way. A field left out (canonical encoding leaves out defaults) would cost
  a byte as a hole instead of nothing, and so would every retired id of an unfrozen type,
  forever. Ids stay in `schema.lock` regardless, since members reorder freely. With small ids
  in one byte, keys cost the same as positions for a full record and less for a sparse one.
