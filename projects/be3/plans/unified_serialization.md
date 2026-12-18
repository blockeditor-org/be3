# One serialization format, ready to freeze

Depends on: none at the plan level; see each step.

be3 encodes what it saves and sends in several ways, each defined in its own place:
`be_block_model` documents as CBOR keyed by name, registers as serde in CBOR, bincode
(tabletop), postcard (be-server's rows, many of the refs database's, ops frames), and the WIT
protocols that are left (the server protocol, `be3:sandbox`) over postcard through
be-wasm-ops-bindgen, whose `with` maps records onto hand-written Rust types whose field order
must match by hand. This plan moves all of it onto one format, `projects/be3/crates/be-wasm-schema`, whose
crate docs describe it (with be-wasm-schema-derive, be-wasm-schema-lock and be-wasm-interface).

Nothing is frozen and nothing will be when this lands (projects/be3/guides/frozen_formats.md): builds still
refuse each other unless their build ids match. The goal is that freezing later only adds a
marker, with every rule an older build relies on already in place.

## Design

- **What an older build refuses.** A widened number, or a unit variant become a struct variant,
  is readable by newer builds only: an older build given the new value refuses the whole value
  it is in (a `Wire` mismatch), not just the field, unless it is held in a `Kept<T>`. Types read
  by builds of both ages hold such fields as `Kept<T>`, or wait to write them until older
  builds are gone.
- **Protocols are defined in Rust** (projects/be3/decisions/wit_describes_the_wasm_boundary_and_rust_the_frames.md):
  `#[interface]` (be-wasm-interface, re-exported as `be_wasm_ops::interface`) over traits, each
  method's and argument's id in the lockfiles, so an argument list grows as a record does. WIT
  stays only for the wasm boundary (projects/be3/plans/a_component_model_boundary.md). What it keeps from
  WIT, so the protocols stay describable in any language and close to the component model:
  - async funcs, `Stream<T>` and `Future<T>` as WASI 0.3 has them, as arguments as well as
    results (a stream the caller feeds), back-pressured as the kernel's are;
  - resources with constructors, methods and a destructor, owned (`Document`) or borrowed for
    the call (`&Document`), dropping an owned one ending it as canceling an op does;
  - a closed set of value types: records, variants, enums, `Option`, `Result<T, E>`, lists,
    maps, sets and `flags` (named bits that can grow);
  - worlds, what each kind of guest imports and exports: projects/be3/plans/a_smaller_app_protocol.md step 5
    owns their design (the core and the grants), and builds the macro's part;
  - `@since` and `@unstable` as `#[since(..)]` and `#[unstable(..)]`, recorded in the lockfile,
    for the version negotiation freezing builds and for parts freezing leaves out;
  - names independent of Rust, derived from identifiers by fixed rules, for the generated
    description;
  - shared ids in one place (`be_wasm_ops::ids`).
- **Secrets.** What the bindgen did stays: a `#[secret]` argument is zeroed once decoded,
  including what `Unknown` and `Kept` copy of it and the input a borrowed decode read it from,
  and the frames and answers (`ZeroedBytes`) a secret travels in are zeroed as be-wasm-interface's
  docs say.
- **Saved data.** Signed bytes keep their own encodings
  (projects/be3/decisions/signed_bytes_keep_their_own_encodings.md); an imported log entry
  (`ExportedEntry::sealed`) stays postcard, since its hash is what its importer signs. A moved
  type inside a row still on serde travels as its bytes (be-block-client's refs.rs
  `schema_bytes`); a refs row is its version byte then be-wasm-schema's bytes (`schema_row`).
- **JSON-edited types** (decided): JSON stays for files people edit and tools' output. A type both
  saved and edited as JSON gets a JSON text encoding of its descriptor from `Schema` (field names
  from the descriptor, variants by name, unknown fields kept), not a second derive. Until that is
  built, such types stay on serde.
- **Ids of a frozen type can collide across branches** (decided: accepted): two branches that
  each add a field take the same id. projects/be3/guides/frozen_formats.md says so.
- **Unfrozen types keep retired ids**, so their ids only grow (decided: expected).
- **Fields by position were set aside**: each value still needs its wire type so a reader can
  skip what it does not know, so a slot costs a byte either way, a field left out (canonical
  encoding leaves out defaults) or retired would cost a byte as a hole instead of nothing, and
  ids stay in `schema.lock` regardless, since members reorder freely.

## Steps

Every type a step moves loses its `usize` fields (each made `u32` or `u64`, or written as one
with `#[schema(with = u32)]` where the code indexes with it), and each hand-written serde impl it
meets (`Hash`, `BlockRef`, `Marks`, `Sequence`, `BlockMetadata`, ...) gets a descriptor and
examples.

1. **Saved data outside documents.** Commits, manifests, metadata and be-server's rows move from
   serde (CBOR, postcard) onto `Schema`, as the refs database's other tables already have. Done
   when none of them is written through serde. Touches be-block-commit, be-block-store,
   be-block-content, be-server.
2. **Documents and registers.** `be_block_model`'s stored form and registers onto
   be-wasm-schema's encoding. More than a move:
   - **Block references** as `Reference`, so `references` finds them in data a newer build
     wrote, for the graph and reclamation.
   - **Parts**: today's CBOR tags (`PART(hash)`, `SPLICE([...])`, UUID tag 37) become a design
     on the wire types, a spare one if a part reference needs its own, and splitting a list
     across parts reckons with fixed 4-byte lengths. The 16–64 KiB thresholds are measured in
     CBOR bytes today; measure them again.
   - **What an unknown critical field locks** (decided): in the model it locks one object, which
     can still be moved or removed, where `NotUnderstood` fails the decode. So objects and
     registers are held as `Kept<T>`, which fails only whoever asks for the value, and also
     gives "an undecodable register keeps its bytes".
   - **Collaboration**: an older peer receiving an edit it does not know keeps it in the
     journal and relays it without applying it, and locks the document; relays forwarding
     payloads unopened (step 8) treat the key's flags as opaque.
   - **Marks' values** (decided): be-lib-sequence's `marks.rs` `enum Value { Bool, Int, Text }`
     becomes an open `Schema` enum; the format gets no dynamic value.
   - `Kind::registers_accept_missing_fields` and `schema::freeze`/`check_frozen` retire for the
     lockfile and frozen records, and `read_stored` and other CBOR dumps for `dump_as`;
     projects/be3/guides/frozen_formats.md and projects/be3/guides/blocks/content_types.md say so.

   Done when be-block-model writes no CBOR. Large: split by the bullets above where it helps.
3. **JSON text encoding.** The JSON encoding of a descriptor (Design, JSON-edited types), and
   the types both saved and edited as JSON moved onto it. Done when no type is both `Schema` and
   serde for JSON's sake.
4. **`#[interface]`'s missing parts.** What the Design list keeps from WIT and be-wasm-interface
   does not have yet: `Future<T>`; streams as arguments and from exports; borrowed resource
   arguments; a `flags` derive in be-wasm-schema; `#[since]` and `#[unstable]`; names
   independent of Rust and a descriptor of each interface recorded for other languages. Done
   when each is built and tested in be-wasm-interface-test. Worlds are not this step
   (projects/be3/plans/a_smaller_app_protocol.md step 5).
5. **The last protocols moved** from WIT and be-wasm-ops-bindgen to `#[interface]`, carried in
   the format in place of postcard, with method ids from the lockfile. The stack's types are used
   directly, so the bindgen options `with`, `encodings`, `lenient` and `inline` go from these
   crates' `generate!` calls (be-block-protocol's, be-wasm-sandbox-api's), and with them
   `be_wasm_ops::wire`'s byte encodings (`Bytes`, `FallibleBytes` and what only they use) once
   be-wasm-gpu-abi's `encodings:` no longer names them:
   - 5a. The server protocol (be-block-protocol's `wit/`, today `schema: true` so the block-type
     protocol takes its types), with projects/be3/decisions/server_protocol_is_unversioned.md rewritten.
   - 5b. `be3:sandbox` (be-wasm-sandbox-api), and be-wasm-sandbox-host on it.
   - 5c. The refs database's tables whose values are server protocol types, which stay on serde
     until 5a: `Session`, `Summary`, `Key`, `Wrap`, `Outbox`, `Unsent`, `Listing`,
     `ListingEntry`, `LogEntry`, the journal rows and `Unsure`. Depends on: 5a.

   Done when be-wasm-ops-bindgen is used only by be-wasm-gpu-abi (its async calls' ticket
   lowering, projects/be3/plans/deferred/wasi_webgpu_async.md), by its own tests, and by the tests of its
   glue, which stay as they are: be-wasm-ops-local-test and be-wasm-ops' `#[cfg(test)]`
   `generate!` on `test-wit` (`src/lib.rs`). projects/be3/plans/deferred/wasi_webgpu_async.md step 2 then
   deletes the generator with those two.
6. **Opening the protocols' enums.** Every converted enum is `#[schema(closed)]` for now, as
   WIT's were; this opens them (a `#[schema(unknown)] Other(UnknownVariant)` case), since hosts,
   apps, type modules and servers ship separately, and handles `Other` wherever one is matched:
   an unknown request is refused, an unknown event or key ignored, an unknown state shown as the
   nearest known one, never a panic. What opens: everything the host sends an app or a type
   module, and every request one makes; `Key`, since new keys appear; and every enum of
   `be3:stack` and `be3:root`, which nothing may rely on shipping as one build. What stays
   closed: small fixed sets, the modifier-like flags and be-lib-ui-types' geometry and IME
   enums.
   Depends on: projects/be3/plans/a_smaller_app_protocol.md and projects/be3/plans/a_shared_layout_tree.md, which shrink
   these enums first and rewrite be-sdk-api as this does (never in parallel with them); and
   projects/be3/plans/host_as_platform_adapter.md's steps 5 and 6 (the switch on the web), 8
   (`Reach::Host` removed) and 16 (be-host's own UI deleted), so fewer hosts match them.
7. **The rest.** bincode (tabletop) and the remaining postcard, ops frames among them, with
   projects/be3/decisions/app_libraries_are_coarse.md rewritten (be-wasm-schema in place of postcard and
   serde in the base library). Depends on: step 5.
8. **Transport.** Encode straight into a guest's memory (sized by `encoded_len`), decode
   borrowed in the guest, and forward payloads unopened at hops that only relay; measure first
   which of these matter. The host never decodes in place from memory a guest can write while
   it reads. The write through the guest's `cabi_realloc` is
   projects/be3/plans/a_component_model_boundary.md step 1's: build it once, there.
   Depends on: projects/be3/plans/host_as_platform_adapter.md, steps 5 and 6 (the block stack an instance the
   root spawns on the web), which redraw the hops ops take; projects/be3/plans/a_component_model_boundary.md, step 1.
9. **Secrets zeroed everywhere they travel.** Not zeroed yet: the bytes a caller encoded its
   arguments into before handing them over; a frame once sent, and the buffers of transports
   that are not into a guest's memory (a socket's, the sandbox's); the keys of a map, which
   encoding writes apart to sort them; a stream's items on the side that yields them
   (`yield_item`'s copy into `Frame::Yield`, the copy an outlet's backlog keeps) and on the host
   that reads them (`Incoming::Yielded`, `net::Arrival::Item`), as no secret is streamed today;
   the value `Watch<Encoded>::set` replaces in be-sdk-api's `watch.rs`; and what
   be-host-core's `secrets.rs` (and be-host's `ui/dialogs.rs` until it is deleted) makes a
   secret from before it is one: the recovery words it joins, the `format!("Bearer {}")` of a
   new agent, and its `created.bundle`.
10. **Freezing, when the user asks.** Before the first freeze, since each is permanent after it:
    - the outer message every top-level value (a stored document's root, a protocol message) is
      a field of, so a root can migrate as a field does, and which changes every top-level
      encoding;
    - fixed-width numbers against varints, measured on real documents and edit streams, with
      compression (projects/be3/plans/deferred/compression.md);
    - `MAX_DEPTH`, measured against how deep a wasm guest's stack can go (a list, a map entry
      and an `Option` each cost a level);
    - which frozen structs must keep unknown fields: required for stored and collaborative
      types, so an older build writing one back drops nothing;
    - checking each recorded descriptor of a frozen type, not only the first and the last, since
      data written by a version in between is checked against a later build only as far as the
      rules are transitive, which nothing proves;
    - types keyed by module path: the lockfile and frozen records key types by name, since the
      derive cannot know its type's module path, so two `Schema` types of one name in a crate
      are refused (be-wasm-schema-lock); descriptors key by path. The user prefers the path:
      be-tool-fix-rust-source reads whole files, so it can work it out from the file's place in
      the crate and the inline `mod`s around the type (a `#[path]` attribute aside), with a test
      of two same-named types in one crate. If that proves hard or makes the tool slow, keying
      by name is accepted;
    - one-byte keys for small ids: a key is a varint of `id << 6 | flags | wire`, so only ids 0
      and 1 fit in one byte (protobuf's fit 1 to 15). Rework the layout so the common small ids
      take one byte (fewer bits for flags that are rarely set, such as an escape form for
      `no_copy` and `critical`, or fewer wire types), measured on the stored and wire forms
      before and after, beside the fixed-width numbers above;
    - migrations: a breaking change to a frozen type, made with code on the member,
      `#[schema(migrate(from = PersonV1, with = person_from_v1))]`. The lockfile retires the old
      id, keeping its type, and gives the new type a new, must-understand id; a frozen retype is
      refused unless it migrates. Decoding takes the new id, else decodes the old as `PersonV1`
      and runs the function; encoding writes only the new. Ids are the versions, so no version
      number travels. `be_block_model`'s `#[model(format = N, migrate = path)]` becomes this,
      migrating the document's root.

    Then a handshake that negotiates versions in place of the build-id check, and
    projects/be3/guides/frozen_formats.md and AGENTS.md's principle updated.
