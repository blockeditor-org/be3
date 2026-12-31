# Attaching an online account to an offline one, and detaching it

Depends on: none.

## Goal

- An offline (local) account is an online account with nothing attached. In its settings it can have **one** online
  account attached, and that can be detached again, as a git repository gets or loses its one remote.
- Attaching never mixes files together without saying so first. What is about to happen is shown whole, before anything
  is sent, and what arrives can be told from what was there.
- Detaching leaves everything that is the person's on the device, whole, with its history.
- A stop in the middle of either (a crash, no network, no room) loses nothing and is gone on from.

- An id is never rewritten: the same id is the same file, wherever it is. New ids would mean changing content, the text
  a person wrote included, and only a person's own Duplicate may do that.

Only a personal account's files are meant: nothing goes into or comes out of a company's organization.

## Attaching

1. The person signs in to an account, or makes one, by the pages of the first launch. It gets its own id, keys and
   recovery words from there, as any online account does. An account already signed in on this device can be picked.
2. The page **What will be added** compares the two. Nothing has been sent.
3. On Attach the two become one account on this device at once, and the files are sent in the background like any
   offline work. One can go on writing meanwhile. The offline account leaves the list.

### What will be added

An empty online account gets one line (so many files, so much space), as there is nothing to mix with. Otherwise the
page lists, by name, with number of files and size:

| Group | What happens |
|---|---|
| **New workspaces** | Each offline workspace arrives as a workspace of its own beside those there. Never merged by name: where one has the name of one there, the row says so. |
| **Your offline "My files"** | Arrives as a workspace, "Files from NAME", for My files there has files of its own. (Into My files where that is empty, or where they came from it by a detach.) What was in Unfiled is in a folder in it. |
| **Changed in both places** | The same files, after an earlier detach. Both sides' changes are merged, as after a long time offline. Listed one by one, with those that were deleted on one side. |
| **Added inside workspaces you have there** | Files made since a detach, in a workspace that is on both sides. The only case in which new files land among old ones, so each is listed under its workspace. |
| **Shared with you there** | Files that are on the server under another account, which lets this one edit them. The changes made here are merged into that file, for everyone who sees it. Listed one by one, with whose they are. |
| **Belong to another account** | Files that are on the server under an account that doesn't let this one edit them. They stop the attach until they are dealt with (below). |

- At its foot: all files, all bytes, and the room left. Without enough room Attach is disabled and says how much is
  missing.
- It is all or nothing: there is no picking. No file is left out silently and none is copied to get round it. What shouldn't come is deleted
  first, or the person cancels.
- A list that is long opens group by group. The numbers are always shown.
- Getting it back out: what arrived from another account is in workspaces of its own, so deleting those undoes it. Each
  says in its details where it came from and when.

### Files that belong to another account

Attach an offline account to account A, detach it, and attach it to account B on the same server: A still has the files
there. They are the same files, so the server can't have them a second time for B. The page names the account they belong
to, where this account may know it, and offers:

- **Move them from the other account.** For someone who has both: they sign in to A on this device too, and A hands the
  files to B on the server. They leave A, on its other devices too, which the page says first. Then they are files on
  both sides, and are merged as after any detach.
- **Attach to the other account instead.**
- **Cancel**, and delete them here first if they aren't wanted.

Detaching says this ahead: these files stay the account's on the server, so attach to the same account to bring the two
together again. A different server has none of them, and takes them as new.

What doesn't come: settings, display and input profiles, and open tabs, for which the online account has its own.

## Detaching

"Detach" is not "Log out". Log out forgets the account on this device. Detach keeps the files here and stops them from
following the account.

The warning says:

- These files stay on this device, and also in the online account and on its other devices. From now on they are two
  copies: a change in one doesn't reach the other until the account is attached again.
- Losing this device, or clearing the site's data in a browser, loses the copy here. It has no recovery words.
- What stays behind, by name: what others shared with you, companies' workspaces, contacts, links and sharing. Chats
  come along to read only.
- How much has to be downloaded first, and whether there is room.

Then everything not yet here is downloaded, with progress, and Cancel. Only once all of it is here and checked does the
account become an offline one. If a file can't be had, it is named and nothing is detached. Offline, it says that it
needs a connection.

## How

- **One operation both ways** (`Peer::carry`, a block at a time): carry an account's blocks from one scope of the refs database (server, account,
  organization) to another. Attach carries to the server's, detach to an empty one.
- **Kept as they are**: block ids, data keys, objects, commits. A content's seal names its key and its block and no
  account, so nothing large is written again on the device, and history comes along. The same ids are what
  makes an attach after a detach an ordinary merge, with a common ancestor in the history.
- **Made anew**: access logs, the keys of scopes and every wrap, as they are signed over the organization and by the
  account. Attached accounts share one organization on a server, and a local account's organization is its own.
  A kept data key takes the next epoch where it goes, so keys that both sides made after a detach have epochs of their
  own (`KeyBook::keep_data`).
- **Mine or not** is told by what this account may do with the block there, not by its log's root: a new recovery phrase
  makes that another one.
- **Merged** changes go as one commit does today: the server gets the newest of this side with the merge, not the
  versions between it and the detach. Those stay on the device.
- **My files and Unfiled** have ids worked out from the account, the same in every local account, so these two folders are
  never sent. What lies in them keeps its ids and gets another parent. A link to an offline My files opens the reader's.
- **Sending** is the outbox: creations, then commits in their order. The rows of the new scope and what waits in its
  outbox are written in one transaction. The old scope goes only once the outbox is empty.
- **History** names who made a change by account. The device tells the account of the offline ids it had, so those say
  "You".
- **Links** (`#block/<organization>/<block>`) name the organization. One this account isn't in is looked up in the
  organization of the document the link is in, for every reader alike, so no text is rewritten.
- **Another account's ids**: a server's personal accounts share one organization, in which a block's id is there once. So
  "the same id is the same file" holds for the whole server. Moving files between accounts is the handing over of
  ownership that exists (offered by the owner's record in the block's log, accepted by the other), of each file or
  workspace at the top of what moves, then a move to its place in B. Accepting moves the top alone: the space of all of it
  counts against A until B moves it (`follow_payer`), to the top of the list too. The blocks inside go on naming A as who
  made them and count among A's number of blocks, and A keeps Edit on the top and Manage on those, until B takes A's grant
  on the top away. Then A opens none of it. As A's access went down, what B's device has waiting is sealed again under a
  new epoch before it is sent.
- An organization of its own for every account would let two accounts hold the same id. Rejected for now: sharing, contacts
  and links between people all rest on the shared one, and the same file under two accounts would go on as two.
- **Is it here?** Each block's newest version is held whole, nothing waits, and the server says that nothing of the
  account's changed since the walk began. Otherwise the walk goes on from the change.

## Steps

### 2. Carry an account to a server

Attach to an empty account and to one with files, by the rules above, with stops at every write, in the fleet's fault
sweep. Room is checked before. `Peer::carry` leaves this open:

- Every block and what waits of them in one transaction, the keys put on a block that is there already among it.
- A block with a signed log (`Peer::append`): its entries are signed over the organization, so go as imported history.
  Its commits name a head of that log (`Commit::log_through`), and the server refuses one whose log never had it.
- A creation made again before it is sent, as its place or epoch changed (`Peer::creation_now`), mints a new data key and
  lets the kept ones go.
- A creation refused since another account has the block is told as made where no commit of it waits, as for a workspace
  (`Peer::send_creation`). That refusal is also the only way to know that another account has it: a query answers as
  for a block that isn't there.

### 3. The page of what will be added, and links

Depends on: step 2.

The pages that sign in are `SignInPages` (projects/be3/crates/be-root/src/guest/sign_in.rs), and the account that
came of them is the view's `current` one. Here the offline account must stay open instead, and two things assume that
the account signed in to is the one opened:

- `StackState::account_answered` (projects/be3/crates/be-host-core/src/lib.rs) always calls `switch_account`. The
  request needs a purpose, to open the account or to attach it.
- The pages that write down or ask for the recovery words read the open account's keys (`StackState::keys`). They need
  an account that isn't the open one.

"Attach an account" in the account's settings, and where sharing says that it needs an account. The comparison is made by
the code that carries, not beside it, so the page can't say anything else than what happens.

### 4. Download everything, and detach

Depends on: step 2.

What is written after a detach is sealed under a data key made then, as those it was shared with hold the kept ones.

### 5. Attach again

Depends on: steps 3 and 4.

Same files on both sides, deletions among them (deleted there and not changed here stays deleted; changed here comes
back), files made on either side, files shared with the account, and those handed over from another account.
