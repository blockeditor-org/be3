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
- **`an_offline_edit_on_a_head_it_never_held_merges_with_no_base_once_the_server_pruned_it`**
  (be-block-client) fails about 1 of 1000 runs. Suspected, not confirmed: the server drops the
  replaced version just after it answers the save, not before.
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
- **`what_a_block_that_left_a_tree_became_is_read_again_when_a_read_of_it_fails`** (be-host-stack)
  failed once in December 2026 after 60 s, in the same kind of run: "the stack never reached knew the
  linked block only exists, still linked", with no command, listing or read waiting ("listings
  loading: false, listings failed: 0, progressed: 40, wakes: 9"). It then passed 175 times, 150 of
  them beside its suite. Seen, not explained. Done when: why the block's node never came is found.
- **`opening_a_block_sends_its_editor_the_content_once`** (be-host-blocks) hung once in December 2026
  until its 60 s were over, in the same kind of run. It passed 3 of 3 alone. Seen, not explained.
  Done when: what it waited for is found.
- **`on_e_paper_what_a_person_does_with_a_text_is_drawn_once`** (projects/be3/crates/be-host-tests)
  failed once in a whole run of the host suite in December 2026, on a busy build server, as the
  block picker opened: the root stopped with "be3.text's step in round 1125 ran past 10 s", so "the
  program never answered ["pause", "400"] in 3600 frames". What the step did is not known.
- **`a_root_whose_stack_does_not_start_says_so_until_it_does`** (be-root) failed once in December 2026,
  beside many crates' suites, with "within a few frames, it tries again". It passed 40 of 40 alone,
  six at a time. The test counts frames, not time, while the host reads what is shipped: from the
  code, a read slower than sixteen frames fails it. Done when: it waits for that read itself.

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
  component does (`Toolkit::on_turn`), and asks for one only if its document changed.

## 66. Watched listings

- **Every publish works out every watched listing again.** The host derives each anew to see
  whether it changed. Done when: a publish derives again only the listings that hold what it
  changed.

## 70. A slide's block as it opens

- **A presentation may say a block could not be found while it opens.** `SlideStatus`
  (be-app-presentation) says so of a slide's block that is not placed yet, which may show for a
  frame. Read in the code, not seen. Done when: a test opens a deck a frame at a time, and it
  never does.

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

## 79. A folder moved to another workspace of a local account

- **What this device never listed of it since its start is not indexed where it went**, and may
  still be found by the index it left. With a server both roots are caught up again
  (`search::block_moved`, be-host-stack), but a local account has no catch-up. Read, not seen. Done
  when: everything below is found where it is now, and by nothing where it was.

## 80. Writing offline in a workspace whose index was never read here

- **It is not found until the device connects.** `search::head_of` writes offline on the newest head
  of the index this device holds whole; when it holds none, because others wrote parts it never read,
  what is typed waits for the server. Done when: it is found at once, whatever this device read of
  the index.

## 83. Deleted blocks go along in files and version snapshots

- **An export and a version snapshot take a block's children whether or not its content lists
  them, so its deleted ones too.** `be_block_type_host::transfer::collect` asks the server for the
  children, and `scan` (projects/be3/crates/be-host-stack/src/version.rs) walks `Graph::subtree`.
  Imported or checked out, such a child is made after its parent's head, so it is not placed yet
  (`be_block_graph::Unplaced`) until the parent's next head and shows nowhere, not in Recently
  Deleted either. Done when: neither takes a deleted child, a block restored from a version that
  still had it comes back, and a block deleted since a snapshot shows as removed in it.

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

- **A small manifest can fill any amount of memory.** `Vault::read_range`
  (projects/be3/crates/be-block-store/src/vault.rs) grows as chunks open, but nodes may name one
  well packed chunk thousands of times, so a few objects read as gigabytes. It takes a member who
  holds the block's key. Done when: reading a block whole is held to a limit, or read a piece at a
  time, and such a manifest is refused by a test. `read_range`, `chunk_lengths` and `loaded` also
  still grow a list by what the nodes claim, before any chunk is opened.
- **A block whose head's commit object does not open is not reset.** The reset (`Peer::reset`,
  projects/be3/crates/be-block-client/src/peer/update.rs) seals its blank with the name and the
  rest of the metadata the head defines, which it reads from that commit (`prepare_write`), so it
  fails and the block stays unreadable. Once it is reset, whatever follows its history stops at the
  damaged commit: joining it, opening it offline, sending the blank or sealing it again. Counting a
  damaged commit as one the store lacks (one rule in `CommitStore::try_get`) cured those four and
  was dropped, as each of these then goes wrong without a word:
  - `common_ancestor` (be-host-stack's version.rs) doesn't reach past it, so a merge of branches
    takes the parent as its base and drops this branch's own changes;
  - `reconcile` and `left_from` (be-block-client's offline.rs) merge with no base, which doubles what
    both sides hold; `ancestors_among` has an edit the server took merged twice; `sealed_on`
    (be-block-type-host's replicas.rs) takes a seal for a head to merge;
  - `named_among` (be-block-client's peer.rs) has the clean-up delete past it, parts a fixed build
    could read; `send_pending` never lets go of the damaged head's objects and references.

  A cure has to tell damaged from pruned at each of these, a blank being the one case where no base
  is right. Done when: such a block is reset, its name taken from the server's copy of the metadata
  where that opens and the person told where it doesn't, and it is joined, opened offline and saved
  again, with a test for each caller above.
- **A merge of branches may take the wrong base.** Read, not seen: where `common_ancestor`
  (projects/be3/crates/be-host-stack/src/version.rs) can't reach the commit two heads share, as in a
  history that was thinned, the merge goes by the branch's `parent` as if it were that commit, and
  what this branch changed itself may be dropped with no conflict shown. Done when: a test merges
  over a thinned history, and the merge loses nothing or is refused and said.
- **A past version some of which does not read says nothing of it.** `BlockInfo::unreadable` tells
  of what an open replica said (`Status::misread`), and a preview of a past version has none
  (projects/be3/crates/be-host-stack/src/revisions.rs). The type has to say it of content it is
  handed, as it describes it (`Description`), which changes the interface between the host and the
  type modules: after the first freeze. Done when: the bar shows above one too.
- **What is damaged in a database can't always be found.** A cell of a column removed since, and a
  row's `links`, are shown damaged nowhere, so a move or removal refused for one names no row to
  repair: `refuse_unread` (be-host-blocks' `transfers.rs`) hears only why, not where. The table can
  find them itself, as a map lists its entries that do not read (`unread`, be-block-model): it
  marks such a row, with one action that removes them, and neither the interface nor what is saved
  changes. Not checked: whether removing a `links` entry that does not read can be written as an
  edit. To be built once databases have the shape they are frozen in. Done when: the table says
  which row it is and repairs it, tested for a removed column and for `links`, with a painting.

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

- **A bar over all of a stacked dock doesn't tell a joined dock's pages what it covers**, as it tells the page of
  its own tab, so a page there has no room kept clear of the bar. Done when: they are told, with a test.

## 102. A link copied before the workspace's address is known

- **The first copy of an editor may put links on the clipboard that have only the part after the `#`.** Found by reading:
  `EditorExt::copy_references` (projects/be3/crates/be-sdk-beui/src/editor.rs) reads `Editor::link_base` at the copy, and the
  host tells the address only after it is first asked for. be3 still reads such a link as naming the block, a browser doesn't.
  Done when: a test copies blocks as the first thing an editor does and finds the whole link.

## 103. Map, image and PDF shown in another block

- **Whether they show the whole of what they told the size of, and stay in place while worked in, is not
  checked.** A canvas did neither until it went by `Editor::in_place` (projects/be3/guides/pan_and_zoom.md). Not seen in
  these. Done when: a test of each places it with `BeuiTest::place_in`, at rest and taking the frame.

## 104. Tabs of several documents

- **A page or a folder opens as a document of its own only.** Done when: it can be opened with what is in it as one tab.
- **While two documents show on a phone and the on-screen keyboard is open, both keep their tool bars.** The dock is told
  what covers the window's edges, not that it is a keyboard, so the window has to say that first. Done when: only the
  one typed in shows its tool bar, with a test.
- **A document in a window of the desktop's own (be-app-desktop) has no History**: `RevisionHistory` and the bar over a
  previewed revision are be-app-workspace's. Done when: its menu has it and it opens beside the document.
- **A file found by its words from a dock's Add is opened twice**: once beside the document shown, then once more to go to
  the words (`Workspace::go_to`, projects/be3/crates/be-sdk-shell/src/workspace.rs), as an `OpenRequest` names no document
  to open beside. Done when: one request says both, with a test.

## 105. A dialog another app draws, on a phone

- **The sheet of an Export or an artifact's settings dialog can't be moved by a finger that starts on what it holds**,
  only by its grip. Found by reading, not seen: the sheet is its placer's
  (projects/be3/crates/be-sdk-shell/src/dialogs.rs) and what it holds is another app's document, and a finger stays with
  the view it landed on. `Router::hand_over` (projects/be3/crates/be-lib-input-router/src/lib.rs) gives a press on to a
  placer, but only the dock's carries call it. Done when: a finger's drag that a dialog's own scrolls don't take goes on
  in its placer's sheet from where it began, with a host test that swipes the Export dialog away by its content. Rename
  and the picker could then open in a sheet their placer draws.

## 106. Banning

- **Nobody can ban from the app**, though the server and `Peer::ban` can (projects/be3/guides/blocks/hosted.md, "Banning").
  Found by reading. Done when: who may ban can bar an account from a block's host where the block is shared, with a test.

## 107. Keys from an editor the block's own log doesn't name

Read in the code, not seen. A key from one who is no contact is vouched for by the block's own log
alone (`KeyBook::open_by_log`, projects/be3/guides/blocks/keys.md, "Access logs").

- **An editor whose right comes from a block above isn't in it**, nor is an administrator who seals to
  an account directly. One granted on the inner block only, who is no contact of theirs, can neither
  read nor write under a key they made. Done when: such a key opens and seals, by the logs above that
  show its maker's right, with a test.
- **A reader can't open such a block offline after a restart.** What is kept of a log served in part
  judges no key by itself, so a key from one who is no contact waits until the server is reached. Done
  when: a test restarts a reader offline and the block opens.
- **A removed contact's key can come to seal content.** With a server that hides whom a lowering names,
  they can hand a reader a key naming the head after it, which stays trusted once the whole log is
  read and is written under when the reader may edit
  (projects/be3/guides/blocks/keys.md, "Accepted limits"). The branch `b/hidden-lowering-2` let such a
  key relay presence alone, and was not taken: it opened nearer ways in. A cure holds all of these:
  - a viewer raised to Edit can still write, after a restart too, so the block's root stays pinned,
    weakly or kept with its log;
  - a key good for presence alone is handed to nobody: `Peer::seals` judges its keys after
    `Peer::sealing_target` read the whole log, for every grantee and administrator alike;
  - an administrator's key is trusted, and pins a root in full, only while they still are one, not as
    of the head it names;
  - such a key that carries another root than the one pinned is no good, rather than the block
    `ClientError::Forged`;
  - whatever sorts keys or roots by how they are pinned takes `RootPin::Weak` into account.

  Done when: a test for each of these passes, and one where the reader seals nothing under such a key.

## 108. The fixer's check

- **`be-tool-fix-rust-source --check .` calls the test modules of be-wasm-host and beui-platform-winit unsorted**
  (their `src/tests.rs`), which `./scripts/verify` leaves as they are. Seen. Done when: the two agree.

## 109. A type module that hangs still holds up some commands

- **The loop waits for a module's answer in these** (projects/be3/crates/be-host-stack/src/worker.rs): a
  block's history, its plain file, the content for a copy and a child's change. While one waits, every
  other block's commands do too, until the hung step is ended (`STEP_TIMEOUT`, 10 s). Read, not seen. A flush, a kept batch and an owed seal no longer do. Done when:
  each lets the loop go on, with a test as
  `a_flush_a_hung_type_module_does_not_answer_holds_up_no_other_block` is one.

## 110. What is typed in a block being imported is in memory alone

- **An edit of a block whose import is still uploading waits for that upload** (`Command::types`,
  projects/be3/guides/blocks/host.md): with a server that stops answering, the app being killed
  meanwhile loses it. Read, not seen. Done when: this device keeps it as it is typed, with a test that
  ends the process before the upload is through.

## 111. Two commands still wait for the server in the worker's loop

- **A move of a block this device never saw and new content for a block that is not open** ask the
  server in `apply` (projects/be3/crates/be-host-stack/src/worker.rs: `Peer::set_parent`, `Peer::find`,
  `Peer::force_update`), so one that does not answer stops all typing meanwhile. Read, not seen. Done
  when: each waits beside the loop, with a test as `typing_goes_on_while_a_restore_waits_for_the_server`
  is one.

## 112. A device that only showed a checkout can't move it to another branch offline

- **Switching offline says "the connection is gone"** on a device that has run no version command in
  that checkout yet: it lists the branches, but reading the repository's block for the command asks
  the server (`read` in projects/be3/crates/be-host-stack/src/version.rs). Nothing is changed or held
  up. Seen in a test. Done when: a checkout's status keeps what its commands read, and
  `a_branch_not_on_this_device_is_not_shown_offline_and_holds_up_nothing` needs no branch of its own.

## 113. A canvas's editor holds much memory

- **The canvas app takes about 15 MB for every 100 things of a canvas it shows**, as an editor or as a
  preview (`app-embeds` and `app-canvas` of projects/be3/guides/performance.md). Measured; what holds it is
  not known. It is why no more than `MOST_OPEN` large previews keep their editors
  (projects/be3/crates/be-sdk-root/src/children/most_open.rs), and it matters as much to a canvas that is
  open. Done when: a heap profile says what holds it, and it is less or this says why not.

## 114. The storage page counts what a branch lacks and doesn't show it

- **A checkout is larger in the treemap of storage than what it shows adds up to**: the blocks other
  branches have, and the versions of clashes sorted out, lie in it beside its root
  (projects/be3/guides/blocks/version_control.md), and the server's size of its tree counts them, but no
  tile names them (`Graph::is_put_by`). Read, not seen. Done when: a tile says how much they are.
