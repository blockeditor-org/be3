# Backlog

Depends on: none.

The running to-do list, grouped. Every item says what "done" looks like.
Fixed items are removed as they land.

## 12. Large folders

- **A folder listed again as each block made in it drains.** The host asks for a shown
  folder's `Children` listing again after the drain sends each creation in it
  (`Graph::relist_around` on `Drained::Created`), and each answer is the whole folder: the
  server's pages, `Refs::listed` and `Graph::listed` are each linear in it, so making N
  blocks in a shown folder reads O(N²) in all, bounded only by the relists coalescing while
  one is under way. Measured on debug builds, a re-read of 1000 children took about 17 ms,
  of which `Refs::listed` was 1.4 ms: the answer, not applying it, is the cost. Parked until
  measured to hurt (an import of thousands of files into a shown folder, say). Done when: the folder is
  brought up to date from what changed (the tree pages the graph already follows, or the
  block's own summary) rather than listed whole, with a test bounding the listings read per
  block made.

## 22. Headless runtime

- **A deployed `be` hosting a block.** `be BLOCK host` has run only against apps staged beside a
  `be` built here, never against a release. Done when a test hosts a block through a deployed
  `be`, its app read from a release served as the mirror does, as
  `a_deployed_be_reads_a_block_through_its_releases_type_module` reads a type module.

## 48. The network capability's loose ends

Left in `be3:capabilities`' `net` (be-wasm-capabilities-api, its host's `host::Net`, served
natively by be-wasm-capabilities-host and in the browser by be-wasm-capabilities-shim):
- **`cookies` sends the page's.** In the browser a request with `cookies` sends the page's cookies
  for its origin (the gateway's credential among them), which is fine while plugins are trusted
  (projects/be3/decisions/plugins_are_trusted_for_now.md). Parked until plugins stop being trusted. Done when:
  the credential granted to an instance only for the hosts it may reach.

## 56. Replicas and keys

- **A replica's online flag lags its connection.** After a reconnect, a `Peer` replica reports
  itself offline for a while after its connection is back. Done when: the flag follows the
  connection's state as it changes, with a test that reconnects and sees it online in the
  same settle.
- **A diverged replica's journaled edits after it closes.** Decided: keep them, give them again,
  and make them a conflict where they no longer apply. Today a replica that has diverged (or
  whose seal cannot merge) keeps its journaled, unsealed edits only in the device journal when
  it closes, and reopening online passes them over because the server has a journal. Done when: on
  close they go somewhere durable (the device journal or a kept submission); reopening offers
  them again even online; edits that no longer apply become a conflict record
  (projects/be3/guides/blocks/version_control.md), with a be-block-type-host test that makes a replica
  really diverge.
- **An administrator's new phrase and a member's write.** A member's write that races an
  administrator setting a new phrase can be sealed under the key being replaced. Done when: the race
  shown by a test and closed, or shown harmless with the reason written in projects/be3/guides/blocks/keys.md.

## 59. Audits

- **An import's signature can pass for something its importer said.** An author signs an entry's
  id and a hash (`be_block_protocol::log_signed`): for what they say, of the salt, the app's id
  and the payload (`Said::hash`); for history they import, of `IMPORTED`, its place, the history's
  length and the entry (`ExportedEntry::sealed`). Only the second hash covers which of the two it
  is, so bytes signed as one can be read as the other. The first 32 bytes of an import's are then
  the salt, and the app's id and its length fall in the exported entry's id, which whoever made
  the file chose. So someone who gives an account an export to import, holds the new block's key
  and has the server's help could show that import's entry as a message the importer wrote. Done
  when: `Said::hash` covers `SAID` first, as what it seals does, a test shows an import's
  signature verifies as nothing said, and projects/be3/guides/blocks/keys.md ("Signing what a
  person writes") says so. Depends on: the user's word, since it changes what is signed.

## 60. Flaky host tests

Each fails a whole `./scripts/verify` when it flakes.

- **`push-web-host-test`** (projects/be3/crates/be-host,
  `a_push_shows_who_wrote_what_where_once_and_signing_out_forgets_its_endpoint.mjs`). It failed 1
  of 5 fresh runs in December 2026 with "page.evaluate: Target crashed" in the settle of Ada's
  page's setup (`ready`), while Dev's page was open, before any press. It has not crashed since,
  in 35 fresh runs on the build server (about 2.4 GB resident at most). The cause is not known.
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
