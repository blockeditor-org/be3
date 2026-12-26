# One serialization format, ready to freeze

Depends on: none at the plan level; see each step.

This plan moves everything be3 saves and sends onto one format, `projects/be3/crates/be-wasm-schema`, whose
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
  stays only for the wasm boundary. What it keeps from
  WIT (what is not built yet: projects/be3/plans/deferred/interface_parts.md), so the protocols stay describable in any language and close to the component model:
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
- **Secrets.** A `#[secret]` argument is zeroed once decoded,
  including what `Unknown` and `Kept` copy of it and the input a borrowed decode read it from,
  and the frames and answers (`ZeroedBytes`) a secret travels in are zeroed as be-wasm-interface's
  docs say.
- **Saved and signed data** (decided): all of it is in the format, but for the exceptions
  projects/be3/decisions/everything_saved_or_signed_uses_one_format.md lists. Steps 11 to 17 move what
  is not.
- **JSON** (decided) stays for source people write and tools' output, never for a type be3 saves.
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
meets (`Marks`, `Sequence`, ...) gets a descriptor and
examples.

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
8. **Transport.** Encode straight into a guest's memory (sized by `encoded_len`), decode
   borrowed in the guest, and forward payloads unopened at hops that only relay (a key's flags opaque
   to them); measure first
   which of these matter. The host never decodes in place from memory a guest can write while
   it reads. A frame is already written through the guest's `cabi_realloc`
   (be-wasm-canonical's `Owed::pay`), from a copy the host holds.
   Depends on: projects/be3/plans/host_as_platform_adapter.md, steps 5 and 6 (the block stack an instance the
   root spawns on the web), which redraw the hops ops take.
9. **Secrets zeroed everywhere they travel.** Not zeroed yet: the bytes a caller encoded its
   arguments into before handing them over; a frame once sent, and the buffers of transports
   that are not into a guest's memory (a socket's, the sandbox's); a stream's items on the side
   that yields them (what `Producer::send` encoded, an outlet's backlog) and on the host
   that reads them (`Incoming::Yielded`, `net::Arrival::Item`), as no secret is streamed today;
   and the credentials of a block's agent, which be-sdk-api's `BlockAgent` holds as a `String`.
   Frames held as `ZeroedBytes` from where they are encoded to where they are decoded do most of
   it, in place of `ZeroedFrames` and the calls of `scrub`.
10. **The bytes' layout**, permanent after the first freeze:
    - the outer message every top-level value (a stored document's root, a protocol message) is
      a field of, so a root can migrate as a field does, and which changes every top-level
      encoding;
    - fixed-width numbers against varints, measured on real documents and edit streams, with
      compression (projects/be3/plans/deferred/compression.md); one of them, not a choice;
    - one-byte keys for small ids: a key is a varint of `id << 6 | flags | wire`, so only ids 0
      and 1 fit in one byte (protobuf's fit 1 to 15). Rework the layout so the common small ids
      take one byte (fewer bits for flags that are rarely set, such as an escape form for
      `no_copy` and `critical`, or fewer wire types), measured in the same run;
    - lengths over 4 GiB, for every length: a large payload is inside messages and lists whose own
      lengths are 32-bit too. A length of `u32::MAX` says that a u64 follows, refused where 32 bits
      would do;
    - `MAX_DEPTH`, measured against how deep a wasm guest's stack can go (a list, a map entry
      and an `Option` each cost a level): it can be raised later, not lowered.

    Step 15 comes with it, as parts.rs writes this layout by hand.

Steps 11 to 14, 16 and 17 change bytes, so what an earlier build saved is deleted. Steps 11 to 14 come
before any storage is frozen (projects/be3/plans/freezing_block_types.md); 16 and 17 may come at any time.

11. **Signed data.** The one enum of all a be3 signing key signs, checked as
    projects/be3/decisions/everything_saved_or_signed_uses_one_format.md says, in place of:
    - postcard: access log entries, what of them is signed and the steps a server serves, and the
      level an opened link's endorsement holds (be-block-keys' access.rs); `NameCard` (its lib.rs);
      `ExportedEntry::sealed` and `Said::sealed` (be-block-client's peer/log.rs);
    - bytes joined by hand: escrow epochs, authorship, log heads, log entries (be-block-protocol), and
      the retirement, invitation and share link endorsements. Authorship gains the organization, which
      it leaves out today. The app id `by_app` frames becomes a field of what the salted hash is over,
      never one the server reads;
    - `Reduced`, the six flag bytes in an entry's hash that its reader works out from its kind: the
      signer writes them as fields;
    - what no signature is over, but every key row holds: `CarriedKey` (access.rs), and what a key
      change seals (be-block-keys' lib.rs);
    - the log head peers relay (be-block-client's peer/forks.rs).

    Seals to an account, to oneself and to an invitation gain a byte that names their scheme, so a new
    cipher, or compression, can be told apart. Then drop the postcard dependency.
    Depends on: step 10.
12. **Block files.** be-block-client's transfer.rs writes a `.block` file by hand and refuses any
    version but its own. After its magic, make it one message of `SavedBlock`s, which already derives
    `Schema`. It holds content over 4 GiB today, and must after.
    Depends on: steps 10 and 11.
13. **Files and the search index.** Both are a length, a header in the format, then the raw payload
    (be-block-content's blob.rs, be-block-search-index), so a reader finds the payload without loading
    it. Make a file a struct of exactly two fields, the header, a message, and the payload: a field
    added beside them would be written after the payload, out of the part a replica loads, so all that
    is added goes in the header. The index is its header and its many parts, likewise. be-wasm-schema
    gains reading a message's first field from a prefix of it, saying where the next one's contents
    start (also when they are empty and left out), and writing all but the last field's contents. The
    payload stays a part of its own, so changing the header still uploads only the header.
    Depends on: step 10.
14. **Row keys of the refs database.** One key type a table, encoded, in place of UUIDs joined to
    big-endian numbers and `encode_raw` with a UUID after it. `edits_wait` finds a block's keys by their
    first 16 bytes: block becomes each such key's first field, and it looks for that field's encoding.
    Depends on: steps 10 and 11 (both change refs.rs).
15. **Document parts.** be-block-model's parts.rs writes and reads the headers of values and lists by
    hand, in the layout be-wasm-schema gives them. Have it call be-wasm-schema, so the layout is
    defined once, in one change with step 10.
16. **No JSON for saved types.** Delete be-wasm-schema-json, once neither user is left:
    - a standalone beui program's `preferences.json` (beui-host-window) becomes a file in the format;
    - app manifests are compiled. `ManifestDocument` (the source) gets serde types of its own for the
      six fields that borrow the app protocol's, `AppManifest` (what the host uses) derives `Schema`,
      and be-tool-package's stage converts one to the other, so a bad manifest fails the build. The
      staged index is in the format too, and an app embeds the compiled bytes rather than the text.

    The Linux installer reads `apps.json` and manifests as untyped JSON and takes a failure for no app;
    the root sends the stack a manifest's text; and `app!` embeds the text with `include_str!`: each
    moves too. So do `be sync`'s index (be-block-sync's index.rs), the login session's `installed.json`
    and the credentials of an account's agent (be-host-stack's accounts.rs), all JSON by serde.
    Never in parallel with projects/be3/plans/a_smaller_app_protocol.md, which rewrites the manifest too.
17. **Paintings.** beui-paint-format's types become `Schema` types, unfrozen, in place of CBOR, and
    be-lib-cbor goes. Every painting is written again, which `previews` cannot show, as it reads both sides
    with one build: the change compares each old painting decoded with the new one, and their total size
    and reading time before and after. Update
    projects/be3/decisions/paint_snapshots_instead_of_screenshots.md, which says CBOR.
18. **Before a frozen type first changes.** None of these changes bytes:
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
    - migrations: a breaking change to a frozen type, made with code on the member,
      `#[schema(migrate(from = PersonV1, with = person_from_v1))]`. The lockfile retires the old
      id, keeping its type, and gives the new type a new, must-understand id; a frozen retype is
      refused unless it migrates. Decoding takes the new id, else decodes the old as `PersonV1`
      and runs the function; encoding writes only the new. Ids are the versions, so no version
      number travels. A document's root migrates the same way.
19. **A handshake that negotiates versions** in place of the build-id check, once protocols are to be
    frozen, which saved data does not need. It replaces
    projects/be3/decisions/server_protocol_is_unversioned.md.
