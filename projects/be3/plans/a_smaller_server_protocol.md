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

enum Principal { Account(AccountId), MembersOf(SpaceId, Role), Link(PublicKey) }
enum Role { Post, Read, Write, Manage }
enum Because { OwnType, Grant(SpaceId) }               // the space whose log grants the app
```

`Principal` and `Role` are what signed access records name. Collection ids, names, headers and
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
| Sharing a nested block | a new space including `MembersOf` the old, and `SetItem` for its subtree |
| Settings | a space where the owner's managers write and its readers read |
| Owner-only | a space with one member |
| Join (hosted blocks) | `Post`, on the hosted block's space |
| Share link | the `Link` principal, whose holder signs their own grant as now |
| `KeyWork` | derived by clients from the access log and the wrapped keys |
| Not writing under an outdated key | `Check::Members`: a member removed since fails the write |
| Chat send with attachments | `Append`, the `drafts` to `carried` edit and `wake`, one write |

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
- **A large share holds the one writer** (measured above), as `MAX_OPS_PER_WRITE` (256) exists to
  prevent. Either one change moves many items, or it goes in batches with the subtree readable in
  both spaces between them.
- **A device indexing a workspace reads every header once.** Showing one does not.
- **Backlinks across spaces** are read from each space the reader has.

## Steps

### 1. The access design, on paper

The riskiest part. be-block-keys' `access.rs` signs grants, openings, bans, owners and the parent
records that place every block; a space has one log instead of one per block. Write the design into
this plan, and get it reviewed against each entry of projects/be3/guides/blocks/keys.md, "Accepted
limits" and "What the server can and cannot do". None may get worse unless the user accepts it. It
must answer:

- **Nested authority.** What a record signed by a manager of an including space names, and what a
  lowering there commits to (`Authority::Inherited`, `Entry::below`), now per space and not per
  block. The server refuses spaces that include each other in a circle.
- **Moving an item between spaces.** Today a signed parent record stops the server, with someone
  removed since, from placing a block where they can read what is written to it. A header sealed
  with the space's id is not enough, since an old member holds the data key: the header needs a
  placement signed on the old space's log. Within a space nothing is signed.
- **Escrow.** Administrators reach a space through the organization's escrow key, not by reading
  the organization's space key, which members hold. A space made owner-only says so in its root, so
  that neither the server nor a device escrows it.
- **Role-limited wraps.** `MembersOf(space, Manage)` cannot be served by wrapping under a key that
  space's readers hold.
- **Rotation** when a space, not an account, is taken out of another.
- **Bans, owner transfers, share links and `Post`** as records of a space's log, and how someone
  with only `Post` checks the host (projects/be3/guides/blocks/hosted.md).
- **App records**: a manager's grant to an app's publisher, and one that blocks connected apps in
  the space, and what a device must check before it `Reach`es an item for either reason. They are
  designed here, though connected apps come later, so the log has room for them before anything is
  frozen.
- **Agents bound to a block** (projects/be3/decisions/a_sandboxs_terminal_host_is_a_block_bound_agent.md)
  as members of a one-item space.

Done when the design is in this plan, with a decision file for each choice above.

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
cost). It decides how a large share is written.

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
