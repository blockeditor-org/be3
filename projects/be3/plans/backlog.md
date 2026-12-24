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

## 73. A program that hangs under Windows

- **Nothing in be3 ends it.** Closing its window only ever asks (`WM_CLOSE`), as its process may own
  windows the person did not close (Explorer's, every Store app's). Done when: a program that
  stopped responding can be ended by an action of its own that says so, apart from Close.

## 74. A drop a program reads late

- **It may get nothing, or the next drop's files.** smithay's `ServerDndGrabHandler::send` does not
  say which drag a program reads, so the compositor (be-host-wayland's `selection/files.rs`) keeps
  the files of one drag only, and a new one replaces them. Done when: each drop's files stay
  readable until its program says it is done with them, and a program that reads a drag still over
  it gets no other's.

## 75. A window dragged out of a snap

- **It keeps the size it filled.** A snapped or maximized window dragged by its bar moves as large
  as it was. Done when: it goes back to the size it had before, under the pointer.

## 76. An app on displays of different scales

- **It lays out every view at its first one's scale** (`ModuleRunner::ratio`, be-sdk-beui-platform),
  so its bars on the other display are laid out for the wrong pixels. Done when: each view is laid
  out at its own display's.

## 77. Docks sent whole

- **A change to one part of a dock sends all of it.** One tab renamed, or one window moved, sends the
  dock's whole declaration (`dock-declaration`) or its whole layout (`dock-hosted`), found by
  comparing it with the last, and any screen changed sends the app all of its screens
  (`AppCall::Screens`). Only a tab's picture is left out while it is the same. Done when: each sends
  the tabs, windows, bars and screens that changed, by their ids, and none is compared whole.

## 78. Super with nothing focused

- **It does nothing.** A key goes to what has the keyboard, and Super tapped alone is heard only on
  its way there (be-sdk-root's `intercept.rs`), so on a desktop where nothing was pressed yet it
  opens no Apps panel. Done when: it opens it whatever has the keyboard, or nothing.

## 79. A folder moved to another workspace is searched only as it was listed

- **What this device never listed of it is not indexed where it went** until the next start's
  catch-up, and the index it left keeps finding it. `Command::SetParent` (be-host-stack's
  `worker.rs`) queues the block and what the mirror holds below it. Done when: everything below is
  found where it is now, and by nothing where it was.
