# Draft: what AGENTS.md says once the first formats are frozen

For the user to approve with the freeze (projects/be3/plans/freezing_block_types.md, step 3). The
quoted text takes the place of "Ignore backward compatibility for data" in AGENTS.md's design
principles. It is written by hand and no test compares it with the code: whoever freezes or thaws
something changes it too.

> - Some data is frozen: every later build must read what an earlier one wrote, so that no update
>   loses it (projects/be3/guides/frozen_formats.md).
>   - **Never changes:**
>     - how a value is encoded, and how a document splits into parts;
>     - how a key is made from a recovery phrase, a link's code or another key, and how bytes are
>       sealed, signed and hashed;
>     - what a signature covers (`SignedBytes`, `Reduced`) and what names a row on a device
>       (`ObjectKey`, `PlaceKey`, `WrapKey`, `ReplacedKey`, `UnnamedKey`);
>     - the id of a field, a variant, a metadata key or a block type;
>     - what a field is while it is not set;
>     - the cases of an enum frozen `#[schema(closed)]`, such as the kinds of key and of a saved part,
>       what a log is of, how an entry is written or served, and the colours of a workspace's tags.
>
>     Another way of doing one of these is a new thing beside the old, which stays readable.
>   - **Only gains fields and cases:**
>     - the documents of texts, folders and workspaces, and the headers of images and files;
>     - commits, manifests, block metadata (which gains keys) and `.block` files;
>     - access logs and signed logs, identities, the kept keys, escrow, and letters;
>     - what an account's own block holds: contacts, links, retired keys;
>     - what a device keeps in the rows of `be-refs.sqlite3`: heads, summaries, keys, what waits to be
>       sent, and all of a local account;
>     - an agent's credentials, which are JSON.
>
>     A type says what an older build does with a field it does not know: keeps it, refuses the value
>     (`gains_critical`), or why it may drop it.
>   - **Changes by a migration:** the tables of the server's `metadata.sqlite` and of a device's
>     `be-refs.sqlite3` and `accounts.sqlite3`, each by a step in its `Database`. A new table, or a
>     column with a default, needs none.
>   - The compiler and the tests refuse most changes that would break this. **Nothing catches a
>     changed meaning with the same bytes:** a time that was in seconds and is now in milliseconds, a
>     number counted from another start, a text now read by other rules. Add a new field instead.
> - Everything else changes however a change needs, with no migrations and no fallbacks for old data:
>   every other block type (databases, canvases, terminals, PDFs, audio and video among them),
>   settings, sessions and tabs, edits no commit holds yet, thumbnails, search indexes, listings, and
>   the protocols between builds.

Steps 4 and 5 of the plan move databases and canvases from the last group to the second.
