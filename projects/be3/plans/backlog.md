# Backlog

Depends on: none.

The running to-do list, grouped. Every item says what "done" looks like.
Fixed items are removed as they land.

## 57. The outbox

- **Content over the metadata limit is found out only by its seal.** The server refuses a commit
  whose metadata is over `be_server::limits::MAX_METADATA_BYTES`, such as a database whose
  prefix is 70 KB, and the block is saved no more until an edit makes it pass. Clients do not
  know that limit, and metadata derived from content is known only once an edit is applied.
  Done when: such an edit is refused where it is made, before the order numbers it.
- **A seal refused as the outbox drains is made once more, and told late.** A flush leaves its
  seals to the drain (`Replicas::keep_all`), and one the drain takes back (`Drained::TakenBack`)
  only has the replica rejoin. It seals the same content again at its next pause or flush, and
  the person is told once that is refused as it is published. A drain's own notice goes as the
  outbox is found empty (`report` clears `sync_error`), so for a block no replica here holds
  the lease of nothing stays said. Done when: a refusal the drain hears pauses the replica as
  one it hears itself does, and is told for as long as it stands.
- **A log entry whose new key never comes waits unsaid.** `Peer::seal_waiting` leaves it unsealed
  at every drain, where a commit is set aside after `WITHHELD_DRAINS`. Done when: the person is
  told, and may take the entry back.
- **A key may be judged while the log that judges it is still being read.** `Peer::read_logs`
  marks a log read for a key (`Peer::log_reads`) before the read answers, so a second send under
  that key meanwhile goes by what was kept of the log. Found by reading. Done when: a test holds
  the read, and the second send waits for it.
- **A session state over its limit reads as content at fault.** The server answers
  `InvalidRequest` for a journal base over `MAX_BASE_STATE_BYTES` as for metadata over its limit,
  so the person is told an edit may make the block pass. Done when: the two are told apart.
- **An edit the server took may show as not sent.** When a drain sends one commit of a block and
  has another refused, the open replica hears only the refusal: `drain_outbox` (be-host-stack's
  worker.rs) passes over a published commit of a block it counts among the refused, and
  `Lacking::drained` (be-sdk-type-guest) marks every kept edit as failed, whatever commit holds
  it, so a chat message the server has offers to be sent again. Found by reading, not yet run: to
  reproduce, offline, send a chat message, let it seal, give the chat a name of 70 KB, and
  reconnect. Marking only the edits of the commits named needs those named as the replica kept
  them (`Peer::resealed_as`), and be-sdk-test's `drain` to name real commits. Done when: that test
  is written and only the refused edits are marked.

## 59. The clipboard

- **A copy in the root's own UI beside an editor's still rendering.** Copies are ordered among
  the stack's editors (be-host-blocks' `Services::copying`), but the root puts its own on the
  clipboard itself, so an editor's copy started before it and rendered after it takes its place.
  Done when: whichever was started last is what the clipboard holds, with a test copying in the
  root's UI while an editor's copy renders.

## 60. Flaky host tests

Each fails a whole `./scripts/verify` when it flakes.

- **`push-web-host-test`** (projects/be3/crates/be-host,
  `a_push_shows_who_wrote_what_where_once_and_signing_out_forgets_its_endpoint.mjs`). It failed 1
  of 5 fresh runs in December 2026 with "page.evaluate: Target crashed" in the settle of Ada's
  page's setup (`ready`), while Dev's page was open, before any press. It has not crashed since,
  in 42 fresh runs on the build server (about 2.4 GB resident at most). The cause is not known.
  It is not two pages booting at once or a browser shared between tests: Ada's page opens once
  Dev's has settled, the sign-in portal's page is closed by then, each account has a browser
  context of its own, and each test a browser. Memory is suspected: two pages' renderers peak
  near 1.5 GB each while the second boots, less since the gpu shim and the app workers stopped
  holding what they had read (the browser's peak while Ada boots went from 5.04 GB to 4.43 GB).
  Left unexplained are 490 MB of malloc in the renderer and 516 MB in the gpu process, which the
  memory-infra dump does not break down. The apps' own modules (be_root 24 MB, file_tree 37 MB,
  workspace_ui 50 MB) are about half name section, kept for backtraces
  (projects/be3/buck/wasm/defs.bzl), and half beui's generics at opt-level 0. A failing web host
  test now says whether the kernel killed processes for memory during it and prints the end of
  what Chromium wrote (projects/be3/buck/program/web-host-test.mjs): start from those the next
  time it fails. Done when: why the browser's page crashes is found (memory under two pages,
  or the page itself), and the test passes 20 fresh runs.
- **`discarding_the_unsent_edits_of_a_block_demoted_mid_edit_leaves_nothing_of_it_kept`**
  (projects/be3/crates/be-host-stack). It failed once in December 2026, in a run of many crates'
  tests, waiting for "counted 1" after the relay came back: the unsent edits were set aside, but
  the block stood at 3 for 60 s, its replica at this device's head and not the server's, with
  nothing owed and nothing under way. That is a viewer shown an edit the server never took, so
  suspect the rejoin as a viewer rather than the test. Done when: why the replica keeps its own
  head is found and fixed.

## 61. The search index's commits

- **Each commit lists every object of the index again.** A publish writes a `commit_objects` row
  for every object of its commit and deletes those of the commit it replaces in its retention slot
  (`thin_history`), whatever it changed. For an index of 457 objects in an organization of 2,000
  blocks that is about 4.5 ms of a publish's 20 ms, and at 20,000 blocks 7 of 27 (release build,
  December 2026), where writing four rows takes 0.2 ms. It needs a commit to take over the rows of
  the one it replaces, so the retention planned before anything is written, and rows keyed by
  something both commits name. Parked until measured to hurt. Done when: a publish writes only what
  differs between its commit and the ones it adds to and replaces, with a test that bounds the
  rows written per publish by what the publish changed.

## 63. The outbox's waiting edits

- **Sending many waiting edits costs their square.** Each edit sent reads every one still waiting
  of its block (`Refs::pending_for`), and each read copies every waiting commit with its list of
  chunks. One read that lends a block's operations and may stop early would take its place:
  `settle` needs ids and parents alone, up to the commit just taken, `beside` those ahead of its
  commit, `send_appends` a batch, and `drain_outbox` the sequence numbers. `settle` may stop there
  only while a commit waits after every one it descends from, which has to hold after edits are
  sealed again (`replace_publishes`) and restored (`restore_unsent`). Done when: sending n waiting
  edits copies each a bounded number of times, held by a test that counts what the outbox is read
  (`Outbox::visited`), for a log's entries too.

## 64. The focus ring as F6 moves the keyboard

- **F6 into a window that starts with a bar of tools shows nothing.** The keyboard moves there, and
  no control of it has the focus (`Document::focus_window`), so nobody sees where they are until
  they press Tab. The app hears only that it has the keyboard (`Input::Focus(bool)`), not that a
  key brought it there. Done when: the root says so, a window F6 moves to focuses its first control
  with a ring, bar or not, and a press in a bar still leaves the focus alone.

## 65. Frames that show nothing

- **An app draws a frame for news that changes nothing it shows.** Only a frame takes what an
  editor heard into its signals, so a text draws one that presents nothing after each key, as it
  hears the edit was saved. Done when: a shown editor takes news in outside a frame, as a host
  component does (`Instance::pass`), and asks for one only if its document changed.

## 66. Watched listings

- **Every publish works out every watched listing again.** The host derives each anew to see
  whether it changed. Done when: a publish derives again only the listings that hold what it
  changed.

## 67. Being stopped by the system

- **be-host handles no SIGTERM, and on Windows no end of the session.** Its own Restart, Power off
  and Log out ask about what is not saved first (`login_session/power.rs`), but a shutdown it did
  not ask for (`systemctl poweroff`, the power button, another session's) stops the process where
  it stands, losing what the apps have not handed the stack and what it has not written. Done when:
  SIGTERM closes be-host as a person's Close anyway would, after waiting on the apps and the stack
  for at most a few seconds, with a test that stops a driven host with a text just typed in, and
  Windows' `WM_QUERYENDSESSION` does the same.

## 68. What a program's window lost to the root

- **The root heeds none of what a program asks of the desktop beside its picture.** The compositor
  still answers and tests each (be-host-wayland's `Windows` and `WindowInfo`), but nothing carries
  it to the root: a pointer lock does not hold the platform's cursor (`pointer`), so a game's camera
  stops at the screen's edge; a program that inhibits shortcuts still loses them to the desktop's
  chords (`inhibits_shortcuts`), and Super+Escape takes nothing back (`restore_shortcuts`); a field
  tapped does not open the on-screen keyboard (`typing`); a program's own title bar neither moves
  nor resizes it (`grab`). Done when: each works under the root, with a host test of each.
- **Files dropped on a program's window, and text copied outside.** `RootShell` takes the platform's
  file drags and its focus for the root, so the compositor hears of neither
  (`compositor/clipboard.rs`): a file dropped onto a program does nothing, and text copied outside a
  desktop in a window never replaces what a program copied. Done when: a program under the root takes
  both.

## 69. A tab two docks deep, and its host's menu

- **A tab's own host adds nothing to its menu there.** A session's tab shows its editor's menu and
  the workspace's block entries after it, but a tab of an editor's own dock that joined the
  session's shows the editor's entries alone, though be-sdk-api's PROTOCOL.md says the hosting
  tab's are appended at the root. Done when: they are, or the protocol says they are not.

## 70. A slide's block as it opens

- **A presentation may say a block could not be found while it opens.** `SlideStatus`
  (be-app-presentation) says so of a slide's block that is not placed yet, which may show for a
  frame. Read in the code, not seen. Done when: a test opens a deck a frame at a time, and it
  never does.

## 71. A refused rename

- **A name that is refused goes back without a word.** Someone who may only view a block renames
  it, sees the new name for a moment, then the old one. Done when: they hear why.

## 72. The window's zoom in space

- **The zoom makes nothing in the panels larger.** With Space over be-root, what be-root asks of
  the windows' scale (`host.scale-windows`) zooms the host's window, which holds Space's scene, and
  not be-root's panels. Done when: the zoom scales the compositor's windows as Space shows them.
