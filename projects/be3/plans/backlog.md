# Backlog

Depends on: none.

The running to-do list, grouped. Every item says what "done" looks like.
Fixed items are removed as they land.

## 56. Replicas and keys

- **A contact's old seals after the two link again.** When a contact's chain of key changes breaks
  and a new link gives this account its new key, what it sealed from the old one opens for no
  device (`reseal_relinked` leaves it unread), but key work still counts it, as `opens` in
  be-server's keys.rs takes every contact's seal to the account's current key. The key is never
  sealed again, so the reader stays locked out until the scope rotates. To reproduce: Ann shares a
  workspace with her contact Ben, who reads none of it yet; Ann takes a new phrase; delete the
  key change from Ben's mailbox before he reads it; Ben accepts a new link of Ann's; an editor
  tends; Ben reads the workspace and gets `Locked`. Read from the code, not yet run. Done when that
  is a be-block-client test and Ben reads it.

## 57. The outbox

- **A move of a block with a refused edit is never sent.** Once the server refused an edit to a
  block it has (`Drained::SetAside`), the drain sets whatever the device does to the block next
  aside too (`refs.refused` in `Peer::drain_outbox`), with no message. That is right for a later
  commit, which goes on the refused one, but the server would take a move. To reproduce, from
  be-block-client's `a_publish_the_server_refuses_as_invalid_is_set_aside_not_sent_again`: after
  the drain that sets the publish aside, `keep_move` the block into another folder, drain, and
  read its parent from the other device: it has not moved. Found by reading, not yet run. Done
  when: that test is written and the move goes through, while the block's later commits still wait
  with the refused one.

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

- **Each commit counts every object of the index again.** A publish takes and charges a
  reference on every object of its commit, and releases those of the commit it replaces in its
  retention slot (`thin_history`), so a block indexed costs the server as much as its search index
  has parts, whatever it changed: about 530 objects in a folder of 2,000 blocks, where the server's
  work for one block made alone was 39 ms, 28 ms more than at 25 blocks (release build, December
  2026). Parked until measured to hurt. Done when: a publish writes only what differs between its
  commit and the ones it adds to and replaces, with a test that bounds the references written per
  publish by what the publish changed. A first part, on the server alone: an object both the new
  commit and the one it replaces hold keeps its count and charge, rather than having each taken
  and then released.

## 62. The canvas's fitted region

- **A canvas fitted to its shapes clips the outer half of their strokes.** `Entities::region`
  (be-app-infinite-canvas's `root/entities.rs`), which a preview, a thumbnail and the camera fit
  to, is the union of the shapes' boxes (`entity_bounds`), while a stroke, an arrowhead or a
  rough line reaches past its box (`item_bounds`, what an export covers). The region is also the
  size a canvas is embedded at, so covering the strokes there moves the content of every embedded
  canvas. Done when: a thumbnail of one thick-outlined rectangle shows its whole outline, with
  the exporter and the region taking one reach.

## 63. The focus ring as F6 moves the keyboard

- **F6 into a window that holds only a bar of tools shows nothing.** The keyboard moves there, and
  no control of it has the focus (`Document::first_pressed`), so nobody sees where they are until
  they press Tab. The app hears only that it has the keyboard (`Input::Focus(bool)`), not that a
  key brought it there. Done when: the root says so, a window F6 moves to focuses its first control
  with a ring, bar or not, and a press in a bar still leaves the focus alone.
