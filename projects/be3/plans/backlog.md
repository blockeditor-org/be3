# Backlog

Depends on: none.

The running to-do list, grouped. Every item says what "done" looks like.
Fixed items are removed as they land.

## 22. Headless runtime

- **A deployed `be` hosting a block.** `be BLOCK host` has run only against apps staged beside a
  `be` built here, never against a release. Done when a test hosts a block through a deployed
  `be`, its app read from a release served as the mirror does, as
  `a_deployed_be_reads_a_block_through_its_releases_type_module` reads a type module.

## 56. Replicas and keys

- **A key sealed to a phrase its reader is replacing.** A member's device seals a key to another
  account (`Peer::seals`, `PutKeys::Rows`) with the key a log named as it looked, while that account
  takes a new phrase. Whether the server stores the wrap just before the move or after it, the wrap
  stays sealed to the replaced key. When the sender is no contact, no device of the reader opens it
  (`KeyBook::open_sealed` tries a retired secret only for a contact), and key work lists only keys
  with no wrap (`key_work`), so no one seals it again: the reader lacks the key until the scope
  rotates. Done when: a be-block-client test has the reader's new phrase open the key in both
  orders, with a retired secret opening nothing more than it does now.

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
