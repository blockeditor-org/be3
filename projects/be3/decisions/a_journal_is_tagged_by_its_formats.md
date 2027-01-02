# A journal is tagged by its formats, not its build

Decided: the tag of a block's session and journal is a hash of the formats its type writes there
(its content, operations and session state, and the journal's own entries), not of the type
module. A build replays any journal of its own formats, whoever wrote it.

The tag was the module's hash, so every update dropped the edits no seal held yet, on the server
and in the journal of a device that was offline, though most updates change no format.

Builds never mix in a live session: server and client refuse each other unless their build ids
are equal (`be_lib_build_id::compatible`). So a tag only ever tells the build that comes after an
update what the one before it left, and two builds that apply one operation differently never
apply it side by side. An operation applied otherwise after an update gives every device the same
content, but not the one its author saw, so a change of meaning needs a change of format
(projects/be3/guides/type_modules.md, "Peers").

What is still lost: the unsealed edits an update that changes one of those formats finds, and
those on a commit gone for good or in a part that no longer reads. The person is told. How much that
is: projects/be3/guides/frozen_formats.md, "What is not frozen".

## Rejected

- **Setting the order aside on the server for a device that can read it to seal.** After an
  update none comes back: every device takes the new build, or is refused. It would keep a
  second order for each block, for nobody.
- **Sealing it with the type module of the build before.** Every device would keep or fetch a
  second module of each type, and run it at the update, to save what a format change alone loses.
- **Making an entry again as a new edit.** An edit that is numbered is never made anew: a seal of
  the old order may wait in another device's outbox, or its author may be out of reach and
  submit it again, and it would count twice.
- **Hashing only what the bytes depend on.** Descriptors name types and fields, so a rename
  changes the tag and an update that makes one loses unsealed edits, as a change of format does.
  A hash without names would need a second reading of every descriptor, to save what
  no seal holds yet at an update that renames.
