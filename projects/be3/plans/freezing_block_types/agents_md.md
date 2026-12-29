# Draft: what AGENTS.md says once the first formats are frozen

Two texts for the user to approve with the freeze (projects/be3/plans/freezing_block_types.md,
step 3). They are written by hand, and no test compares them with the code: whoever freezes or thaws
something changes the section too. Steps 4 and 5 of the plan move databases and canvases in it.

## The section

A section of its own, right after the design principles:

> Frozen formats (projects/be3/guides/frozen_formats.md). Every later build must read what an earlier
> one saved, so check here before you edit a type that is saved:
> - Never changes:
>   - the encoding (be-wasm-schema) and how a document splits into parts (be-lib-parts)
>   - how keys are derived and bytes sealed, signed and hashed (be-block-keys)
>   - the ids in `schema.lock`, and those of metadata keys and block types
>   - an enum marked `closed`, what a signature covers (`SignedBytes`, `Reduced`), and the row keys of
>     be-block-client's refs.rs
> - Only gains fields and cases, every type marked `#[schema(frozen)]`:
>   - documents: be-type-text; `Folder`, `Workspace` and `FileHeader` in be-type-workspace;
>     `ImageHeader` in be-type-image
>   - be-block-commit, be-block-content's metadata, access logs (be-block-keys, be-block-graph), the
>     account's block (be-block)
>   - what a device keeps, and `.block` files (be-block-client)
>   - an agent's credentials (JSON)
> - Changes by a migration: the tables of `metadata.sqlite` (be-server), `be-refs.sqlite3`
>   (be-block-client) and `accounts.sqlite3` (be-host-stack)
> - Not frozen: every other block type (databases, canvases and PDFs among them), settings, sessions,
>   edits not yet in a commit, thumbnails, search indexes, and the protocols between builds
>
> Nothing catches a changed meaning with the same bytes (seconds that become milliseconds): add a
> field instead.

## The principle

In place of "Ignore backward compatibility for data":

> - Ignore backward compatibility for data that is not frozen: change any saved or serialized format
>   however a change needs, with no migrations, renames kept for old names or fallbacks for old data.
>   The frozen ones (Frozen formats, below) change only by adding to them, and a failing frozen test
>   means the change is wrong, not the test, unless it says that older builds still read it and asks
>   for a new record.
