# A smaller server protocol

Depends on: none.

be-server stops knowing what a block is. It keeps **spaces** (who shares what) and opaque
**items**, orders and relays what is written to them, and enforces access, quotas and history.
Block types, the tree, references, commits and settings kinds become the clients' alone.

Today the protocol (`projects/be3/crates/be-block-protocol/src/requests.rs`) has 29 queries, 27
ops and 10 topics behind its five calls (projects/be3/decisions/server_protocol_is_five_calls.md),
over 59 tables. The server interprets, beside accounts:

- **the tree** (`BlockParent`, reference edges and their order), for inherited access, trash,
  `KnowExists`, backrefs, the payer, `Query::Tree` and key work;
- **block types**: `be_block_graph`'s settings, search index, thumbnail, prefixes, tags, workspace
  and Unfiled, each with rules in be-server (`blocks.rs`, `retention.rs`, `organization.rs`);
- **commits**: each one's parents, in plaintext;
- **some content**: it decrypts the organization's settings to read its policies.

Every new kind of block with a rule of its own changes the server. The aim is fewer concepts and
less that the server learns, not less work in total: much of what goes moves into
be-block-client and be-host-stack, which decrypt and so can do it.

**The test for anything added to the protocol later:** it is a case of its own only if the server
must behave differently for it. Otherwise it is entries in an item.

## The model

- **A space** is who shares something: its members and their roles, its access log, its payer and
  its key epochs. It replaces today's key scope (`BlockGraph::scope`): a workspace, a block shared
  apart from what is around it, an account's own shell and a block's settings are each one. A
  block with no access of its own is in the space of what it lies in.
- **An item** is an opaque thing in exactly one space: a sealed header, collections of entries, a
  signed log and live data. A block is an item and its id the item's, so a link still names a block
  by id alone. Its type, name, parent and wrapped data key are in the header. Items have no order or
  tree the server knows of.
- **An entry** is a named value in one of an item's collections, replaced as a whole. Head,
  versions, journal and backlinks are entries.
- **An item's log** is what its authors add: today's signed log unchanged
  (projects/be3/decisions/a_blocks_records_that_only_grow_are_a_signed_log.md).
- **Live data** is held in memory for a connection: presence, who hosts, the host channel.

Every space has an item under its own id for what belongs to the space rather than to a block:
wrapped keys, backlinks, and what is in the trash.

Rows are keyed by item, never by space, so moving an item changes its row and none of its entries.
A throwaway model in SQLite (100,000 items, 10,000 of them moved with 50 entries each,
`synchronous=FULL`, on an agent VM) measured:

| | |
|---|---|
| move 10,000 items, rows keyed by item | 0.26 s |
| the same, rows keyed by space and collection | 6.5 s |
| catch up on 1,000 collections of which 100 changed | 7 ms |
| read 200 headers by id | 2 ms |
| read all 90,000 headers of a space | 0.4 s |
| the slowest edit while such a move runs | 0.2 s (0.8 ms typical) |

These bound the storage alone: no sealing, access checks, accounting or network.

## The protocol

Three calls replace `read`, `unfollow`, `write`, `send` and `events` for everything about blocks.
Each names its organization, as now. Dropping a read's stream ends what it followed. What an
account keeps with the server (signing in, contacts, invitations, the mailbox, phrases, push
endpoints, agents) stays as it is, as calls of its own beside these.

```rust
async fn read(&self, organization, source: Source, follow: bool) -> Result<Stream<Batch>, Error>;
async fn write(&self, organization, checks: Vec<Check>, changes: Vec<Change>, wake: Option<Wake>)
    -> Result<Written, WriteError>;
async fn objects(&self, organization, asks: Vec<ObjectAsk>) -> Result<Vec<Option<Url>>, Error>;

enum Source {
    Spaces,                                            // the caller's, with role, size and payer
    Members { space, held: Option<HeldEntry> },        // the space's access log
    Items { space, after: Seq },                       // headers changed since, and ids that left
    ItemsById(Vec<ItemId>),                            // wherever they lie; none if not readable
    Entries { item, collections: Vec<CollectionId>, page: Page },
    Log { item, page: Page, known: Option<u64>, redactions_after: Option<u64> },
    Live { item },
    Reached,                                           // a connection's items and their keys
}

enum Check {                                           // any that fails refuses the whole write
    Entry { item, collection, name, seq: Option<Seq> },    // none: must not exist
    Item { item, seq: Option<Seq> },
    Members { space, seq: Seq },
}

enum Change {
    CreateSpace { space, root },
    AppendMembers { space, record },                   // a signed access record
    SetItem { item, space, header },                   // makes it, or moves it
    DeleteItem { item },
    Set { item, collection, name, value: Option<Value> },
    Clear { item, collection, through: Seq },
    Retain { item, collection, policy: Retention },
    Append { item, entries: Vec<NewEntry> },
    Redact { item, place: u64 },
    Show { item, topic, to: Role, value: Option<Vec<u8>> },  // gone with the connection
    Tell { item, to: ConnectionId, message: Vec<u8> },       // delivered now or dropped
    Mute { item, mode: NotifyMode },
    Reach { connection, item, key: Option<Vec<u8>>, because: Because },  // none: no longer
}

struct Value { bytes: Vec<u8>, objects: ObjectChange /* since a named entry */, pinned: bool }
struct Wake { item, mentions: Vec<AccountId>, message: Vec<u8> }

enum Role { Post, Read, Write, Manage }
enum Because { OwnType, Grant(SpaceId) }               // the space whose log grants the app
```

Signed access records are under "The access design". Collection ids, names, headers and
values are bytes to the server; the typed collections (`Head`, `Versions`, `Journal`,
`Backlinks(block)`) are one enum in be-block-client.

- **Order.** Each organization has one sequence, and every write that keeps something takes the
  next number. A stream answers in that order, one batch per write, so a follower never sees half
  of one. An entry replaced before a slow reader reaches it is skipped: the server reads on from
  the reader's last number instead of queueing for it. What was deleted is remembered for a day; a
  reader older than that is told to list again. Live data has a counter of its own, in memory.
- **Logs number their own entries** 0, 1, 2, for unread counts and proofs.
- **Retries.** An append whose id the log holds is answered with its place, and a write that finds
  its entries already there repeats nothing, its `wake` included.
- **Who may what** is one table: `Post` reads live data shown to it and may `Tell` who shows it;
  `Read` reads everything, shows and mutes; `Write` makes every other change; `Manage` appends
  access records, shortens a `Retain`, takes an item out of the space for one its members cannot
  read, and redacts others' log entries (an author redacts their own). An item the caller may not
  read answers as one that does not exist.
- **A connected app** (projects/be3/plans/deferred/connected_apps.md) is a caller of its own kind, a
  connection: it acts as its person, at most at their role, on the items their devices `Reach` for
  it and those it made in the person's Unfiled, and on nothing else: no members, no space's own
  item, no other item's existence. The device knows a block's type, so the server need not: one
  change lets the connection at the item and hands it the item's key. The server drops a `Reach` as
  what it rests on ends: the person's access, the app's grant, or a manager blocking connected apps.
- **Retention stays the server's**, as data instead of a table of types: `be_block_commit`'s
  buckets, given per collection. An entry under a retention is dropped by the server or by a
  manager, not by an editor, so nobody with Edit erases history. The organization's own minimum
  still applies.
- **Objects** are held by the entries naming them, uploaded and fetched by presigned URL, and
  readable by whoever may read an item holding them, under today's rules for proving an upload.
- **The payer** is the space's. An item is charged its own distinct objects; one shared by two
  items is counted twice, which sealing per block makes rare already, so a move adds and takes off
  one number.
- **Organization policies** become plain values an administrator sets
  (`be_block::OrganizationPolicies`), and the server's own account goes (`ServerKey` still derives the
  secret its storage URLs are signed with).

### How today's features map

| Today | Then |
|---|---|
| `Publish` | `Set` head and version, `Check` the head's number |
| A live edit | `Set` in the journal, named by its `OpId`, which `Check` says is new |
| One build per session | the journal's first entry names the build; an edit checks its number |
| A seal and its trim | the publish and `Clear` the journal, one write |
| Session membership, lease | `Show`, stamped with order and role; replicas derive the holder |
| `HoldObjects` | an entry naming the objects |
| Listing a folder | the parent's content names its children; `ItemsById` reads them |
| `Tree`, `Known`, `Roots` | `Items` of each space, and `Spaces` |
| Trash | the header says the block is in the trash, and the space's own item lists it |
| Backrefs | a collection per target in the space's own item, its id keyed so the server learns none |
| Moving a folder | `SetItem` of the folder, `Check` each ancestor's number, so moves cannot make a cycle |
| Sharing a nested block | a new space including the old as `Same`, a `Left` in the old, and `SetItem` for its subtree |
| Settings | a space including the owner's as `Managers` |
| Owner-only | an `OwnerOnly` space |
| Join (hosted blocks) | `Post`, on the hosted block's space |
| Share link | a `ShareLink` record, whose opener signs their own grant as now |
| `KeyWork` | derived by clients from the access log and the wrapped keys |
| Not writing under an outdated key | `Check::Members`: a member removed since fails the write |
| Chat send with attachments | `Append`, the `drafts` to `carried` edit and `wake`, one write |

## The access design

**Not reviewed yet** (step 1): treat it as a proposal. The user accepted what it makes worse than
today, listed below.

What replaces be-block-keys' `access.rs` and the scope, rotation and escrow parts of
projects/be3/guides/blocks/keys.md. What is not named here (identities, contacts, phrases,
authorship, fork detection, the outbox's handling of lowerings, `RESERVATION`) carries over.

### One log per space

Entries are signed and chained by hash as today, and a device takes a space's root only from making
it or from a key that carries it.

```rust
struct Entry {
    space, place: u64, previous: Option<EntryHash>,
    record: Record,
    through: Vec<Link>,          // where the signer's right comes from; empty: this log
    below: Vec<Below>,           // the logs a lowering commits to, now of spaces
    signer, signature,
}
struct Link { space, head: EntryHash }

enum Record {
    Root { creator, identity, kind: Kind, includes: Vec<Include> },
    Member { account, identity, role: Option<Role> },            // none: removed
    Includes { includes: Vec<Include>, closing: Vec<Link> },     // replaces the whole list
    ShareLink { key, role, admits, open }, Opened { .. },        // as today
    Owner { .. }, Ban { .. }, Retirement { .. },                 // as today
    Left { items: MerkleRoot, to: SpaceId, to_root: EntryHash },
    App { publisher: PublicKey, role: Option<Role> },            // Read or Write; none: no longer
    AppsBlocked(bool),
}
enum Kind { Owned, Within, OwnerOnly }
struct Include { space, root: EntryHash, holding: Holding }
enum Holding { Same, Managers, Readers }
```

`Member`, `Includes`, `ShareLink`, `App` and `AppsBlocked` need Manage; `Ban` and `Left` need Write;
anyone may remove themselves. Placement, openings, `Reduced`, `Step` and the flags that existed for
them (`lowers`, `owns`, `administers`, `retires_administrator`) are gone.

### Spaces inside spaces

An `Include` lets everyone who can read one space into another. `Same`: at the role they hold there
(a folder shared apart). `Managers`: managers manage, everyone else reads (settings). `Readers`:
everyone reads (a workspace's prefixes and tags, opened to a folder shared out of it). `Post` never
passes on.

**Every include gives at least Read.** So a space's key can always be wrapped under the key of a
space it includes, and the question of a wrap only some of its readers may open does not arise.

- A person's role is the highest any path gives them, their own `Member` record included.
- A signer whose right comes from an included space names the chain up to it in `through`, as
  `Authority::Inherited` does: the first link is a space this one includes at the record's place,
  each next one the last included as of its head. At most 32 long.
- The server takes an entry only with every head current, refuses includes that make a circle, and
  asks Write on a space before it is included. A device walking includes stops at one it has met.
- **A lowering** is an entry after which someone holds less: a member removed or lowered, a link that
  had admitted anyone closed, an owner's transfer accepted, an include removed or narrowed, an app's
  grant ended, apps blocked. Devices work it out, since whoever seals reads whole logs.
- A lowering or retirement commits, in `below`, to each space whose log holds an entry a lowered
  account signed through this log, **at any link of the chain, not only the last**. This closes
  "Stale links between": taking a space out from between two others is itself a lowering, committing
  to what is below.
- **Taking an include out names the heads it closes** (`closing`: that log and every one above it).
  Nothing later in this log can rest on them, so entries before it are checked against those logs up
  to there and no further, for good. Today such a record stops checking for readers who cannot see
  the old place.

### Who owns a space

`Owned`: its creator, with Manage no record takes away, until a transfer is accepted. `Within`:
nobody; its managers are those of the spaces it includes. Sharing a folder makes a `Within` space, so
whoever shares it gains nothing over its managers. An `Includes` that leaves a `Within` space with no
managers makes its signer the owner. `OwnerOnly`: its creator alone; any record but a retirement makes
the log refused. The kind is in the root, whose hash every key carries, so a server cannot have an
owner-only space escrowed; the version-8 key id goes.

### Keys

A space has a key per epoch, kept in its own item: `keys/{epoch}` holds it sealed to each recipient.

- **To whom**: each account in the log at Read or above; the newest key of each included space; the
  escrow key unless it is `OwnerOnly`; a share link's code, as now.
- **Someone who holds no key of an included space** seals to its members one by one, by the keys that
  log names. Anyone with Write can therefore rotate, where today a person who reaches only the inner
  scope waits for an editor above. A device that holds the outer key replaces those with one wrap.
- **An epoch names its heads**: of its own log, of every log its members come through and of the
  organization's. A lowering after any of them outdates it, so taking a space out of another rotates
  it, and those that include it, by the one rule.
- **Each epoch holds the one before, sealed under it**, so rotating is one write that does not grow
  with the items. An item gets a new data key when it is next written. Today a rotation rewraps every
  data key under it.
- An item's header holds its data keys. A device writes under none it took from a header sealed under
  an outdated epoch: it makes a new one and seals the header again under the current epoch.
- The first device to write under an outdated epoch, or to tend it, makes the next one, `Check`ing
  that it does not exist. `Check::Members` refuses it if the log moved.

### Moving an item to another space

The old space must say so, or the server and someone removed from it could show an item in a space
where they read what is written to it.

- The mover appends `Left` to the old space's log: the Merkle root of the items leaving, the space they
  go to and its root. One entry covers any number of items. Each item's header carries the entry's hash
  and its proof (about 450 bytes for 10,000 items), a **hop**, and gets a new data key.
- A device that holds an item in one space takes it in another only by a hop from the space it holds it
  in, later in that log than any hop from there it already knows, and signed there by someone with
  Write. A header keeps the latest hop out of each space, at most 32.
- An item new to the device is taken where it is found, as a block it never checked is today.
- `Left` goes first and the items follow in batches: what has not moved yet is still whole and readable
  in the old space, and any editor can finish. So step 3 need not make a large share one write.
- The server asks Manage of the old space unless the new one includes it as `Same`. Within a space
  nothing is signed.
- Moving a space is an `Includes`, one entry that puts the new outer space in place of the old one.

### The organization

Its log today is served as a proof path to all but administrators. Without paths it is two logs:

- **Administrators**: the log of the organization's own space, whose managers they are. Everyone in the
  organization reads it whole, guests included, as every path already shows the whole roster and its
  history. Every space but an `OwnerOnly` one includes it, for its managers alone, without a record;
  they read through the escrow key. It is the one include that gives readers nothing.
- **People**: members, invitations and agents, as today, its entries naming a head of the
  administrators' log. Administrators alone read it. The administrators' root names its root, so an
  account pins one hash. Someone accepting an invitation, or retiring a key, signs after the head the
  server names; a wrong one only makes a useless entry.

Everyone in the organization reads what is in its space (its settings), which only administrators
write. They seal its key to each person the people's log names, and an invitation carries it. This
replaces the server sealing it with its own account.

### Who is served what

| Role in a space | Its log | Logs of the spaces it includes |
|---|---|---|
| Write, Manage | whole | whole, as today |
| Read | whole | whole where they are in that space, else warrants |
| Post | warrants | warrants |

A space included as `Readers` signs and seals nothing here, so its log goes to Write and above alone:
two people each given a folder do not learn of each other through the tags both read.

A **warrant** for an account is the entries that show its role, whole: the root, every entry naming the
account, and the same for whoever signed those. Signatures and order (`place`) are checked by the code
that checks a whole log; gaps show, but not what they hold. It replaces proof paths, which kept a
reduced step for every entry.

**Post.** Someone with only `Post` takes the root from the share link's code, or from a log in which a
contact they verified granted them. They are served the warrant of the account that hosts, and require
Write. The host reads whole logs, and checks the member and the bans as now.

**Agents bound to a block** are members, with Write, of a space holding that block and what is below
it. They are in no other.

### Connected apps

An `App` record lets a publisher's apps at a space and those that include it as `Same`, for each person
who connected one. `AppsBlocked` holds for the space and for every space including it, whatever they
say themselves. Before a device `Reach`es an item it checks:

1. the item's header opens under a current epoch, and gives the type;
2. no log up the chain blocks apps;
3. the type is the publisher's, or an `App` record up the chain names the publisher.

It gives the lower of the person's role and, for a grant, the record's. When a `Reach` ends the server
marks the item, and the next to write to it makes a new data key.

### Grants the server changes first

It adds none. A contact link that also shares carries a share link that admits one, as an invitation
does, so the grant is signed by whoever accepts. Removals the server makes itself still take effect at
once and wait for a manager to sign them.

### Against the accepted limits

Each entry of projects/be3/guides/blocks/keys.md, "Accepted limits", with a space for a block:

| Limit | Then |
|---|---|
| What a revoked member held | same |
| Exported logs; Forks; Secrets at rest; Leaked phrase; its two follow-ons | same |
| Withheld revocations; Stale heads on making; Commitments, as served | same |
| Made-up keys; An honest epoch from a demoted administrator | same |
| A sender the log never names | better: every sender is in this log or an included one |
| The first key of a block never checked | same, for a space and for an item |
| A reader checks a sealer only as a contact | better: readers have the space's whole log |
| A key named anew without a retirement | same |
| What `below` tells; What asking holds off | same, and names spaces, not blocks |
| Stale links between | **gone** |
| Which logs a retirement is made in | same, far fewer logs |
| What a parent record proves | same, for `Left`: Manage is the server's check |
| The server's tree | **gone** for keys: a space's key covers its items, with no list from the server |
| A member roots a block an administrator never pinned | same, per space |
| Authorship | the owner's, and nobody's in a `Within` space |
| A Join member's root | same |
| A new phrase grows with the account | better: a retirement per space, not per block |

"What the server can and cannot do" stands but for the tree and which key is newest: the epoch is in
the key, and a device refuses one older than it holds.

**Worse than today**, all four accepted by the user:

1. **Someone removed, with the server, can rearrange or rename items inside the space they were in**, by
   headers under the old epoch, on devices that have not seen better. They gain nothing to read: the
   audience is the same, and nothing is written under their keys. Today a parent record is signed by an
   editor. Signing each header would not fix it, since nothing orders it against the removal.
2. **An item that went through a space you cannot see** is taken as new where you next find it. Today its
   own log follows it everywhere.
3. **A person with only Read, in a shared folder but not in what is around it**, checks what an outer
   manager signed by a warrant, which can hide that the manager was removed since. Such a reader seals
   nothing and writes no content.
4. **Moving a shared folder into another space needs Manage on it**; today Edit is enough within a
   workspace. Moving it within the space around it still needs only Write.

### Rejected in the access design

- **Whole logs for everyone.** Someone given one folder, or a player given one game, would be sent the
  accounts and keys of the whole workspace around it.
- **A signed placement in the item, with no entry in the old log.** Nothing then orders it against the
  mover's removal, which is what `below` exists for.
- **A list of the moved items in `Left`.** 160 KB for 10,000 items, read by everyone in the space.
- **A second key per space for its managers.** Only needed if an include could leave readers out.
- **Item ids derived from their maker's key.** It would close the first-sight limit, but it changes every
  id, those derived for settings and shells among them, to do better than today.

## What changes for people

Each differs from today, and the user accepted all five.

1. **Authors lose automatic Manage** on what they make in someone else's space; the space's
   managers have it. A chat that needs moderators of its own is shared as a space of its own.
2. **Readers are served the whole access log of a space**, not a proof path. `Query::Names` already
   tells a viewer who else may view a block; this adds their roles, keys and past members. It
   removes proof paths (projects/be3/decisions/editors_are_served_whole_access_logs.md). An
   organization's log stays whole for administrators only, and a guest must still learn no member
   of the organization that is not in a space with them.
3. **A link to a block you cannot read says only "unavailable"**: `KnowExists` and its type go. The
   link's own content may carry the type.
4. **Prefixes and tags "visible to anyone inside"** need each separately shared space inside to be
   granted read on them, made with the share
   (projects/be3/decisions/prefixes_and_tags_are_visible_to_anyone_inside.md).
5. **Policies are plaintext to the server**, which reads them today through a key of its own. This
   reverses projects/be3/decisions/server_enforced_settings_are_shared_with_the_server.md.

## What it costs

- **The tree is only as good as its clients.** Checks stop two honest clients racing into a cycle
  or an orphan; nothing stops a buggy one. Clients must read any tree without looping, show orphans
  where they can be found, and repair them.
- **Sharing a nested block writes one header per block below it**, each with its data key wrapped
  anew, where the server now changes one grant. A move across scopes already costs this.
- **A large share would hold the one writer** (measured above), as `MAX_OPS_PER_WRITE` (256) exists to
  prevent, so it goes in batches: what has not moved yet stays readable in the old space.
- **A device indexing a workspace reads every header once.** Showing one does not.
- **Backlinks across spaces** are read from each space the reader has.

## Steps

### 1. Review the access design

The design is written ("The access design", above) by one author and checked by nobody else. Its table
against projects/be3/guides/blocks/keys.md, "Accepted limits", is that author's own reading.

Have it reviewed by someone who did not write it, against each of those limits and "What the server can
and cannot do". Nothing may get worse than today beyond the four entries under "Worse than today",
which the user accepted; anything more the review finds is fixed or put to the user.

Done when that has happened and what it changes is in the design. Its choices become decision files
as step 4 builds them, since until then projects/be3/decisions/ describes what is built.

### 2. Retention and policies as data

Useful on its own, on today's protocol. `CreateBlock` carries a retention and the caps that
`be_server::retention` and `max_index_bytes`/`max_thumbnail_bytes` key by type; the client's type
registration supplies them; only Manage shortens one. Policies become an administrator's op on the
organization, and the server's own account, `Peer::share_with_server` and `KeyBook::server_held` go.

Done when be-server depends on neither be-block nor be-block-search-index for these, and nothing in
it opens sealed content.

### 3. A storage prototype

Depends on: none.

An example in be-server, beside be-block-graph's `access-bench`, holding the schema (`spaces`,
`members`, `items`, `entries`, `logs`, `objects`) with access checks and accounting, and timing:
sharing 10,000 blocks with long histories; a device back after a day following 1,000 items; 100
people typing while someone does the first; opening a workspace of 100,000 blocks; a publish that
changes one part of a 1 GB block (projects/be3/plans/deferred/large_block_history.md has today's
cost). It sets how large a batch of a share may be.

Done when the numbers are here, with a bound for how long a write may hold the writer. If sharing
or typing cannot be kept under it, stop and reconsider spaces.

### 4. The protocol and the server

Depends on: steps 1, 2 and 3.

`Source`, `Check` and `Change` in be-block-protocol, and the store, streams and rules in be-server,
beside the old ones until step 7. The table of who may what is one match, held by a test like
`every_call_states_who_may_make_it`. Signed logs (`log.rs`), objects, the journal's limits, pushes
and the connection limits carry over.

Done when every rule under "The protocol" has a test through a real connection, including: a
refused check changes nothing; a seal and its trim arrive as one batch; a slow follower is never
buffered for; an editor can neither erase a version nor another's log entry; a retried send wakes
nobody twice.

### 5. The client

Depends on: step 4.

`Peer`, `KeyBook`, `Sequencer`/`Membership` and the refs database in be-block-client on the new
protocol: an outbox of whole writes, key work worked out on the device, the holder derived from
`Live`, and the space log. The harnesses and fault relay move with it.

Two live-session rules must keep holding without the server's numbering per block: an edit is
applied once though it is sent again after a trim (`BaseState`'s counter per origin), and a seal
made offline trims only what it holds. The space-wide sequence never goes back, so
`JournalSeal::run` should go.

Done when be-block-client's tests pass on it, those of the outbox, forks, rotation and journals
included.

### 6. The host

Depends on: step 5.

be-host-stack's graph mirror builds the tree from headers and the parents' content: children,
trash, backlinks, parents, shared entry points, tree sizes. Then search and unread counts (which
follow `Items`), thumbnails, settings kinds, version control, export and import, chat's one-write
send, hosted blocks, the share dialog, `be`, `be sync` and terminal hosts. It adds the tree rules
the server kept: no loops, orphans shown and repaired.

Done when the host tests pass, and new ones show: two devices moving folders into each other end
with a tree; a folder shared from inside a workspace opens for its new member, keeps its history
and stays open for the old ones; a chat closed as it sends leaves no attachment in `drafts`.

### 7. Take out the old

Depends on: step 6.

Remove the old queries, ops, topics, tables and `ServerStore::with_graph`; what is left of
be-block-graph moves to the host. Rewrite projects/be3/guides/blocks/server.md, keys.md, client.md
and host.md, and replace the decisions this reverses: server_protocol_is_five_calls,
block_reclamation_by_reference_counting (its parent rule),
storage_is_charged_to_the_trees_owner, settings_blocks_take_their_access_from_their_parent, and
those named above.

Done when be-server depends on no crate that names a block type, a parent or a commit.

## Other plans it changes

Revisit each when step 4 lands:

- projects/be3/plans/deferred/connected_apps.md is written against this protocol. `Reach`,
  `Reached` and connections are built with it, not here; step 1 designs its access records.
- projects/be3/plans/deferred/large_block_history.md: `Value::objects` takes its place, if step 3
  shows a publish costs what changed.
- projects/be3/plans/deferred/proof_paths_with_inclusion_proofs.md: moot without proof paths.
- projects/be3/plans/deferred/chat_moderation.md: a role that may append but not edit is one row
  of the table.
- projects/be3/plans/deferred/search_personal_index.md: blocks shared alone have a space of their
  own, which could hold its own index.

## Rejected

- **Blocks as spaces**, one each: sharing is one record again, but nesting spaces is the tree, which
  the server would hold as before.
- **No items: entries keyed by space and collection.** Fewer concepts, but sharing rewrites every
  entry (measured above), and a link must name a space that moving the block changes.
- **Key prefixes the server interprets** (`members/`, `inbox/`): untyped, and nothing says which
  bytes mean something.
- **Everything as entries, chat included**: anyone with Edit could rewrite others' messages. A hash
  chain made by clients does not replace the log's Merkle tree: two people sending at once collide,
  and a page cannot be checked alone.
- **A readable type or publisher on each item**, for the server to let connected apps at their own
  types: it tells the server what each block is, does nothing for grants over be3's own types, and
  saves no wait, since the app needs the key from the person's device anyway.
- **Access by holding a space's secret**, with no members: removing someone changes the secret of
  every space below, and nothing says who wrote what or whom to notify.
