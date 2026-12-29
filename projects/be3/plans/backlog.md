# Backlog

Depends on: none.

The running to-do list, grouped. Every item says what "done" looks like.
Fixed items are removed as they land.

## 57. The outbox

- **After a restart, an edit the server took may show as not sent.** A replica opened with
  commits waiting and nothing carried from an earlier one shows all they add over the server's
  head as in the newest of them (`Lacking::kept_unsent`). If the server takes the older ones and
  refuses the newest, all of it shows as not sent. Found by reading. Done when: only what the
  refused commit adds does, with a test.

## 59. The clipboard

- **A copy in the root's own UI beside an editor's still rendering.** Copies are ordered among
  the stack's editors (be-host-blocks' `Services::copying`), but the root puts its own on the
  clipboard itself, so an editor's copy started before it and rendered after it takes its place.
  Done when: whichever was started last is what the clipboard holds, with a test copying in the
  root's UI while an editor's copy renders.

- **One block that cannot be read fails a whole paste**, on a canvas with the shapes placed without
  their cards. Read, not seen. Done when: the rest are pasted, and the one is named.
- **A paste overtaken by a copy links what was cut.** It waits for the stack to read its blocks,
  and a copy or another cut meanwhile replaces the records it reads as it is answered. Read, not
  seen. Done when: a paste goes by the cut there was as it was asked for.
- **`plain_file` may read a block the stack let go of again**: it reads the graph after what held
  the block for it may be gone. Read, not seen, and narrow.
- **A block cut in the files and pasted on a canvas keeps its link in the folder.** The host gives it
  the canvas as its parent, and the canvas ignores what it was cut from (`cut_from`; `paste_blocks`
  in be-app-infinite-canvas' `state.rs`). Read, not seen. Done when: it leaves the folder, and an undo
  of the paste puts it back there, with a test.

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
- **`names_that_left_a_tree_while_this_device_was_away_for_months_are_not_found`** (be-host-stack)
  fails no verify, as each test runs in a process of its own there. With the whole crate run in one
  process (the test program started by hand, four threads) it failed each of three times: its first
  search, for "plan", answered nothing for 60 s though the stack was connected and idle. Alone it
  passes in a second. It installs types for the process (`be_host_staged::install_for_testing`), so
  another test's are the first suspects. Done when: the crate passes in one process.
- **`every_session_and_profile_the_settings_name_is_there_to_choose`** (be-host-core) failed once in
  December 2026 after 80 s with "it never got there: None", while the crate's suite and others ran
  beside it. It passed 6 of 6 alone and 5 of 5 with its suite. Seen, not explained. Done when: why
  the view never came is found.
- **`a_listing_the_server_fails_is_asked_again_by_itself_ever_less_often`** (be-host-stack) failed
  three times in December 2026 after 60 s with "never reached failed", each time in a run of many
  crates' suites, the last two with "listings loading: false, listings failed: 1" in what the stack said. It
  passed 4 of 4 alone. Seen, not explained. Done when: why the listing never failed is found.
- **`opening_a_block_sends_its_editor_the_content_once`** (be-host-blocks) hung once in December 2026
  until its 60 s were over, in the same kind of run. It passed 3 of 3 alone. Seen, not explained.
  Done when: what it waited for is found.
- **A commit that meets a damaged head on the server waits for good, and nothing says so.** Its merge
  cannot read the head (`Replicas::merge` answers none), so `merge_diverged` leaves the commit in the
  outbox, and each later drain finds the same. Read in the code, not seen. Done when: the person is
  told that the block on the server is damaged and that their changes wait.
- **`on_e_paper_what_a_person_does_with_a_text_is_drawn_once`** (projects/be3/crates/be-host-tests)
  failed once in a whole run of the host suite in December 2026, on a busy build server, as the
  block picker opened: the root stopped with "be3.text's step in round 1125 ran past 10 s", so "the
  program never answered ["pause", "400"] in 3600 frames". What the step did is not known.
- **`a_root_whose_stack_does_not_start_says_so_until_it_does`** (be-root) failed once in December 2026,
  beside many crates' suites, with "within a few frames, it tries again". It passed 40 of 40 alone,
  six at a time. The test counts frames, not time, while the host reads what is shipped: from the
  code, a read slower than sixteen frames fails it. Done when: it waits for that read itself.

## 61. The search index's commits

- **Each version of a long text has all of it indexed again.** While someone types, each version
  saved has the stack read the block's whole text (up to `MAX_TEXT`), split and fold every word, and
  write and seal a segment holding all its terms, so one letter in 1 MB of Rust costs about 16 to
  20 ms, in steps of about 4 ms. An index by changed pieces needs the text's documents to be
  pieces that stay where they are as the text around them changes (as the text's stored parts do),
  each keyed by its content, positions counted within a piece, and a search for words side by side
  that looks across the edge of two. It needs `search-text` to answer which pieces changed since the
  head the index holds, and the entry below, or every piece's entry is written again. Done when: a
  letter in 1 MB of text indexes a number of bytes that does not grow with the text, held by a test.
- **Each commit lists every object of the index again.** A publish writes a `commit_objects` row
  for every object of its commit and deletes those of the commit it replaces in its retention slot
  (`thin_history`), whatever it changed. For an index of 457 objects in an organization of 2,000
  blocks that is about 4.5 ms of a publish's 20 ms, and at 20,000 blocks 7 of 27 (release build,
  December 2026), where writing four rows takes 0.2 ms. It needs a commit to take over the rows of
  the one it replaces, so the retention planned before anything is written, and rows keyed by
  something both commits name. Parked until measured to hurt. Done when: a publish writes only what
  differs between its commit and the ones it adds to and replaces, with a test that bounds the
  rows written per publish by what the publish changed.
- **An edit of one row writes an entry for every row.** A table entry holds the newest commit its
  document was seen at, so with each edit of a database all its documents are put again, though the
  text of only the changed ones is indexed: with 10,001 rows about 50 ms on the stack's thread, with
  the whole table read, sealed and sent. The rows cannot just be left out: a merge keeps the entry of
  the newest commit per document (`Index::merge`), so a lagging device's older entry or removal of a
  row that was changed and changed back would win over the unchanged one. The index has to hold the
  commit each block was seen at once, and an entry only the commit its text came from; `apply` then
  writes the entries whose text or source changed and the removals, and a merge takes a block's
  entries from the side that saw the later commit of it. A log's documents (`log_puts`) are put
  one by one as of their own arrival and stay compared one by one. It changes the index's format,
  which is not to be frozen (projects/be3/plans/freezing_block_types.md: an index is made again), so
  it can come at any time. Done when: an edit of one row writes a number of entries that does not
  grow with the rows, and a merge with a device that lags keeps the newer block's rows, a row changed
  and changed back and a row removed and undone among them, with tests.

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
  component does (`EditorCore::on_turn`), and asks for one only if its document changed.

## 66. Watched listings

- **Every publish works out every watched listing again.** The host derives each anew to see
  whether it changed. Done when: a publish derives again only the listings that hold what it
  changed.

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

## 73. An X11 program that hangs

- **Nothing says so, so End program is never offered for it.** be-host-wayland asks only Wayland
  programs whether they answer (`State::ping`). Done when: a program that lists `_NET_WM_PING` in
  its `WM_PROTOCOLS` is asked the same way.

## 74. A drop a program reads late

- **It may get nothing, or the next drop's files.** smithay's `ServerDndGrabHandler::send` does not
  say which drag a program reads, so the compositor (be-host-wayland's `selection/files.rs`) keeps
  the files of one drag only, and a new one replaces them. Done when: each drop's files stay
  readable until its program says it is done with them, and a program that reads a drag still over
  it gets no other's.

## 75. A window dragged out of a snap

- **It keeps the size it filled.** A snapped or maximized window dragged by its bar moves as large
  as it was. Done when: it goes back to the size it had before, under the pointer.

## 79. A folder moved to another workspace is searched only as it was listed

- **What this device never listed of it is not indexed where it went** until the next start's
  catch-up, and the index it left keeps finding it. `search::block_moved` (be-host-stack) queues the
  block and what the mirror holds below it. Done when: everything below is found where it is now, and
  by nothing where it was.

## 80. Writing offline in a workspace whose index was never read here

- **It is not found until the device connects.** `search::head_of` writes offline on the newest head
  of the index this device holds whole; when it holds none, because others wrote parts it never read,
  what is typed waits for the server. Done when: it is found at once, whatever this device read of
  the index.

## 81. What is typed as edit access is lost

- **An edit typed into an open block after this account became a viewer, before its device hears so,
  is gone.** The server refuses it (`Submitted::Refused`), its replica takes it out of the content
  and says it was not sent, and it is in no unsent edits; what was sealed or typed offline before
  is. The device can not keep it by itself: a replica in a session follows the server's order, and
  the key to seal a commit with may be outdated. It takes a commit made of the refused edits on the
  block's last head, sealed under a key this device holds and put straight among the unsent, which
  is sealed again when restored (`Peer::reseal`), and so an answer the replica gives with its
  content instead of giving the edits up (be-sdk-type-guest's `Outcome::Refused`). Done when: the
  words are listed among the unsent edits, and Restore sends them once the account may edit again.

## 83. Deleted blocks go along in files and version snapshots

- **An export and a version snapshot take a block's children whether or not its content lists
  them, so its deleted ones too.** `be_block_type_host::transfer::collect` asks the server for the
  children, and `scan` (projects/be3/crates/be-host-stack/src/version.rs) walks `Graph::subtree`.
  Imported or checked out, such a child is made after its parent's head, so it is not placed yet
  (`be_block_graph::Unplaced`) until the parent's next head and shows nowhere, not in Recently
  Deleted either. Done when: neither takes a deleted child, a block restored from a version that
  still had it comes back, and a block deleted since a snapshot shows as removed in it.

## 84. A move the server refuses

- **The block is left where nothing lists it.** `set_parent` is kept in the outbox and the server's
  refusal comes as that is sent, after the move took the block out of its old folder
  (projects/be3/crates/be-host-blocks/src/transfers.rs): the parent goes back and the block reads as
  deleted there, a link in the new folder. Done when: a refused parent change lists the block in its
  old folder again.
- **A new block refused for quota stays behind.** It is set aside among the unsent changes and
  doesn't go again by itself once there is room. Done when: it does, as an account's blocks or
  their limit change, or the notice says that it needs a tap, with a test.

## 85. Returning to the app on Android

- **Android makes the window's buffers anew each time the app is shown again.** Its trace of four
  returns in the emulator has the swapchain take 120 to 350 ms, nearly all of it allocating two
  buffers of the window's size, while the activity's own window, which only holds `BeuiView`'s
  surface, allocates up to three more and they hold each other up. The app's own drawing is next
  to nothing beside it. Drawing into the activity's window itself (`Window.takeSurface`) would
  spare its buffers, about 10 MB each, but the keyboard, the screen reader and the insets go
  through its views. Not measured on a phone. Done when: a phone's trace says what a return
  waits for, and this is either worth it there or removed.

## 86. A start that hung once

- **be-host answered nothing for ten minutes as it started again on the data of a run before.** Seen
  once in December 2026, under strace, in the phone bench (`host-bench phone`) at the second start
  after its import: the process was idle, its main threads in `futex` and `epoll_wait`, its log empty,
  and the first request drive made of it unanswered. It did not come back in 40 runs of the same, 15
  of them with the processors loaded. The cause is not known, nor whether it is old. If it comes again,
  take every thread's stack before ending it. Done when: the cause is found and fixed.

## 87. A layout kept without its files pane

- **What kept such a layout is not known.** Once in December 2026, in one emulator run, the app was
  put behind 1.4 s after its first start since signing in, and every later start of that run opened
  on History rather than Files: the layout kept had none of the files pane's tabs, and those put
  back came in as the one shown. The last part is fixed (a restored layout's missing tabs are placed
  behind, December 2026). The user's phone opened on History for no reason too, on a build before
  that. It did not come back in 15 more emulator rounds, put behind before the first frame to
  6 s after it, nor in some 60 kills and restarts on Linux, and a layout kept after any of the first
  eight frames is whole. If one turns up, keep the app's files before starting it again. Done when:
  what writes a layout before the workspace's panels are in it is found and fixed.

## 88. Moves taken back

Read in the code, not seen.

- **An undo of a move can wait without end or a word.** While a block of the move is also in a move
  queued for a container out of reach, `Transfers::process_step`
  (projects/be3/crates/be-host-blocks/src/transfers.rs) keeps the undo waiting, and every undo and
  redo pressed there after it, and runs them all at once when the device is online again. Done when:
  such a press is refused at once, the person told why.
- **A slide dragged out of a presentation loses its notes from sight.** The slide goes and only its
  block moves, so nothing lists the block of its speaker notes. Done when: the notes go with the
  slide, or the person can find them.

## 89. Changes on their way that are passed over

Read in the code, not seen.

- **An edit made while its block opens is dropped by a crash before the block has loaded.** The
  replica that closed last started the order over, and this device learns so only from the next
  one, once it loaded: what it keeps of an edit until then says it was made before that restart, and
  the opening after a crash drops it (`take_status`,
  projects/be3/crates/be-block-type-host/src/replicas.rs). Done when: the edit is made, as one a
  crash cuts off later is, by reading the restarts from the journal's base as the block opens.
- **A copy can lack a change its source waits for.** `Command::Duplicate` does not wait for a change
  held until its block closed (`Wanted::after_closing`, projects/be3/crates/be-host-stack/src/worker.rs),
  so it reads the source without it. Done when: it goes behind such a change.

- **A change is told to nobody when the server's database fails as it is told.** `advance` and
  `tell_known` (projects/be3/crates/be-server/src/client.rs) return without a word when `advanced`,
  `viewing` or `known_states` fails, after the change is stored: whoever follows the tree or the
  block hears of it only with the next change or connection. Done when: such a change is told once
  the database answers again, with a test that fails the read.

## 90. Stored bytes that are not as they should be

Read in the code, not seen.

- **A small manifest can make a device reserve any amount of memory.** `Vault::read_range`
  (projects/be3/crates/be-block-store/src/vault.rs) reserves up to 4 MiB for each chunk its nodes
  name, and nodes may name one well packed chunk thousands of times, so a few objects read as
  gigabytes. It takes a member who holds the block's key, and a reservation that fails is an error,
  but one that succeeds is filled. Done when: reading a block whole is held to a limit, or read a
  piece at a time, and such a manifest is refused by a test.
- **A block whose head's commit object does not open is not reset.** The reset (`Peer::reset`,
  projects/be3/crates/be-block-client/src/peer/update.rs) seals its blank with the name and the
  rest of the metadata the head defines, which it reads from that commit (`prepare_write`), so it
  fails and the block stays unreadable. Done when: such a block is reset, its name taken from the
  server's copy of the metadata where that opens.
- **A past version some of which does not read says nothing of it.** `BlockInfo::unreadable` tells
  of what an open replica said (`Status::misread`), and a preview of a past version has none
  (projects/be3/crates/be-host-stack/src/revisions.rs). Done when: the bar shows above one too.
- **A blank refused after a restart stays in the outbox.** A reset cut off as it publishes waits
  there (`Pending::whole`). When another device saved over the damaged head meanwhile, the drain
  answers `Drained::Diverged`, and the merge needs the damaged commit as its base, so it fails and
  the block shows the blank here for good. Done when: a commit told whole that is refused is let go
  of, and the block opens on the head the server has.

- **What is damaged in a database can't always be found.** A cell of a column removed since, and a
  row's `links`, are shown damaged nowhere, so a move or removal refused for one names no row to
  repair. Done when: the refusal, or the table, says which row it is.

## 92. Layers drawn again though they look the same

- **A row's hit areas have an app's whole layer composited again.** `changed_area`
  (projects/be3/crates/be-host/src/root/window.rs) compares whole layers, their `input` and
  `keeps_finger` with the rest, which draw nothing. While a list scrolls, its rows' hit areas move
  each frame, so the root window draws all of the app's layer again rather than what the app
  painted. Done when: only what a layer draws counts, with a case in
  the_root_window_redraws_only_the_layers_a_frame_changed.rs.

## 93. What the server holds for its connections

- **Waiting frames are bounded for each connection only.** An account may have 64 connections of
  128 MiB each, so one signed-in client can take 8 GiB of the server's memory. Done when: one
  semaphore for the whole server stands beside each connection's bound, with a test that many
  connections together stay under it and that one of them doesn't keep the others from being served.

## 94. A company's timer that deletes inside a stop

What a stop of the server leaves half done when it comes while a company's timer deletes is tested in
halves, not end to end. Done when: a test stops the server inside such a deletion, starts it again
and finds the deletion finished once.

## 95. Going to where another person is

An editor shows other people's cursors and selections, but nobody can go to one that is out of view.
There was such a jump once: the canvas and the text each scrolled to a peer when the host told them
to. Whatever told them to is long gone, so it never ran. What each did is `reveal_peer` in
be-app-infinite-canvas and the `revealed()` effect in be-app-text's `surface.rs`, as of commit
21f3ed67a6. Nothing in the app lists who is in a document either, so there is nothing to press.

Done when:

- a document shows who else is in it, each in the colour of their cursor, on a phone too;
- pressing one brings their cursor into view, or their selection where they have no cursor there, in
  every editor that publishes where its person is;
- someone who hasn't said where they are can't be pressed;
- a host test has two people in one text and one canvas, one of them out of the other's view, and
  goes to them.

## 96. Two settings blocks of one account

- **A change made while the lower one is unopened is overruled.** Before two devices' first settings
  blocks are merged, the lower's value wins. While only the higher opens and the lower is
  `Unopened::ForNow`, a change goes into the higher, and is overruled without a word when the lower
  opens. Done when: such a change either waits or wins, with a test in
  projects/be3/crates/be-block/src/root_settings/tests.

## 97. Carrying a tab

- **No drag by finger puts a tab in a window of its own.** With a pointer Alt does while dropping, and
  a finger has no such key. The way that exists is the tab's menu, "Pop out into a window". No new
  gesture is wanted for now. Done when: a tablet has a way of dragging a tab into a window that is
  not hit by mistake, shown in the preview as Alt's is.
- **A carried tab scrolls the page it is held over.** Near the edge of a beui page in the dock's own
  document (the demo's; an app scrolls in its own) the page scrolls, and so does the carried page itself
  where it is previewed. A tab lands only in a row of tabs, so only those should scroll for it: a `Carry`
  can say only that it `scrolls_nothing`, and `Reorder` makes the tabs'. Done when: neither page has
  moved after a tab is held at the bottom of one and dropped.
- **A page uncovered in a carry takes the size of the page over it, with that page's tool bar taken
  off**: a canvas under a text is 48 points short until the drop. Knowing its size exactly needs a
  second measured wrapper around the tool bars, and a rule for bars that wrap in a narrow place, or
  the page is laid out again for each place. Done when: the page doesn't move as the tab is dropped.

## 98. A copy put in place as the stack stops

- **A container may name a copy that is never made.** Putting a copy in place
  (`replace_with_copy`) changes the container first and asks for the copy once its type answered
  (`copied_in_place`), of a stack that may have stopped meanwhile, as another account or
  organization is chosen. Found by reading. Done when: the worker makes the copy itself once the
  type answered, before it ends, with a test.

## 99. Work an editor nobody sees does

- **No editor hears that it is hidden.** `Editor::visible` is there to stop such work by, and
  be-app-boat stops asking its network by it, but it is `editor-context.presence`, which be-host-blocks
  (`telling.rs`) sends as true for every editor for as long as it is open. An app asks on in a tab nobody
  looks at, and others see the person as active there. Read, not seen. Done when: an editor in a hidden
  tab hears it at once, though it gets no frame, and a host test shows that the boat asks nothing there.

## 100. An embedded picture on a narrower page

- **A picture in a text spills out of its frame once the window is narrowed.** Seen in December 2026 on
  a glass branch, going from a desktop's width to a phone's: the picture is wider than its card. The code
  below is the same on dev. Not reproduced since; found by reading only: its frame
  (projects/be3/crates/be-app-text/src/root/large_embed.rs) is at most as wide as the picture and has its
  `aspect_ratio`, and `cover` (projects/be3/crates/beui-core/src/base/frame.rs) widens a frame whose child
  measures too high for its width, so a child that still measures the height it had on the wide page
  would push it past the page. Whether the child does is not known. Done when: a test narrows a text with
  a picture and finds it within its card.

## 101. Bars of a dock

- **A bar turned upright shows cut to its grip for a moment.** In a canvas, drag a bar from the bottom edge to
  the left or right one, then switch to another canvas: its bar is only its grip for about three frames, the
  first time and never again. Done when: its first frame has the whole bar, with a test.
- **A bar over all of a stacked dock doesn't tell a joined dock's pages what it covers**, as it tells the page of
  its own tab, so a page there has no room kept clear of the bar. Done when: they are told, with a test.

## 102. A link copied before the workspace's address is known

- **The first copy of an editor may put links on the clipboard that have only the part after the `#`.** Found by reading:
  `Editor::copy_blocks` (projects/be3/crates/be-sdk-beui/src/editor.rs) reads `EditorHost::link_base` at the copy, and the
  host tells the address only after it is first asked for. be3 still reads such a link as naming the block, a browser doesn't.
  Done when: a test copies blocks as the first thing an editor does and finds the whole link.

## 103. Tabs of several documents

- **A page or a folder opens as a document of its own only.** Done when: it can be opened with what is in it as one tab.
- **While two documents show on a phone and the on-screen keyboard is open, both keep their tool bars.** The dock is told
  what covers the window's edges, not that it is a keyboard, so the window has to say that first. Done when: only the
  one typed in shows its tool bar, with a test.
- **A document in a window of the desktop's own (be-app-desktop) has no History**: `RevisionHistory` and the bar over a
  previewed revision are be-app-workspace's. Done when: its menu has it and it opens beside the document.
