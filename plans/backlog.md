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
  of which `Refs::listed` was 1.4 ms: the answer, not applying it, is the cost. Done: when
  measured to hurt (an import of thousands of files into a shown folder, say), the folder is
  brought up to date from what changed (the tree pages the graph already follows, or the
  block's own summary) rather than listed whole, with a test bounding the listings read per
  block made.

## 15. Flaky host tests

- **A seal's lost publish and a joined channel, often at 16 at once.**
  Run straight from be-host-stack's built harness, each in its own temp dir, 16
  at once on 4 cores, `a_seal_whose_publish_was_lost_trims_the_journal_when_the_outbox_drains_it`
  failed 22 of 240 ("the stack never reached counted 5: it made no progress for
  60 s") and `a_joined_channel_opens_to_its_host_and_again_to_the_next` 95 of
  240 ("the channel to the first host closed: []"). Done: each cause found and
  fixed at its source, and each passes 400 runs at 16 at once. Neither failed on
  568d72d49 (2026-11-25): 0 of 1000 each at 32 at once on 4 cores, and 0 of 240 each at 16 at
  once beside two whole-crate runs, nor did `an_edit_sealed_offline_onto_a_seal_the_server_lost_lands_once`
  (0 of 600 at 32), so what failed is not reproduced locally: the next failure's output (a full
  verify keeps it) is what to read. Nor on b46be69e6 (2026-11-26): 0 of 460 each, up to 72 at
  once on 4 cores, and none of them in three runs of the whole crate, each test its own
  process, 32 at once.
  What CI kept of their failures (2026-12-01, the logs of every CI run's failed and cancelled
  jobs since 2026-11-24): the lost seal's test and `an_edit_sealed_offline_onto_a_seal_the_server_lost_lands_once`
  each failed once, on b0e2b9a61 and 6e3f7d005 (both 2026-11-24), the same way: after the drain,
  the counter opened again counted 2 for good, with nothing owed, draining or pending and 0.4 s
  of CPU in 66 s, so it opened on the lost seal and never took the head the outbox published.
  None of the six tests named in this section failed in the 125 CI runs since 2026-11-25. On
  39055ed58, 0 of 96 each at 32 at once on 4 cores, 0 of 48 each at 16 at once pinned to one
  core, and the sealed-offline test 0 of 128 with the relay delaying the server's answers by 20
  to 100 ms. Leads for the count of 2: a replica that is not the holder as it hears the head
  keeps it in `unheld_head` and takes it only on becoming the holder, so a later head it hears
  then (an older one) or a seal it takes by id (`Input::Sealed`, which a seal made offline
  should not be taken as) leaves it on what it opened on. A stalled wait now prints each open
  block's replica head, whether it holds the lease, and the server's head as this device last
  knew it, which tells these apart.

- **A joined block's tabs, once under verify load.**
  `a_joined_blocks_tabs_carry_its_menu` waited for "Referenced by (2)" and saw
  (1), and has not failed since in 240 runs under `stress`. Its next failure
  explains itself: the host log says when a listing's answer left out a block
  the device held as listed there (`log_unlisted_held`); with no such line, the
  missing reference is past the graph, in what the app's `Backrefs` watch was
  told. Done: the cause found from that output and fixed at its source, with a
  test that shows it.
- **Adding to My files offline, about once in 400 runs.**
  `a_device_that_loaded_my_files_adds_to_it_offline_and_the_other_sees_it_once_it_reconnects`
  failed 3 times in 1250 runs under `stress` (12 at a time, `--latency 60`),
  each a different way: busy on an editor's view block whose edits were not
  journaled and owed no seal, at a click in the setup; the other device's files
  pane loading for good while it waited for the block added offline; and, after
  reconnecting, six publishes of one block left in the outbox through each
  drain. Each failure now names its cause: a replica's `unjournaled` in the busy
  reason (a timer a stopped clock never brings, or stuck work), whether the
  failed test's host is in step and with what, and what the last drain answered
  of what it left. Done: each cause found from that output and fixed at its
  source, with a test that shows it.
- **A settings page beside the settings list, painting one glyph two ways.**
  `a_settings_page_and_the_settings_list_show_the_same_block_side_by_side`
  (be-host-tests) painted the glyph over [877, 14, 889, 26] in [230, 235, 243]
  in one run of verify and in [141, 153, 174] when run again: one of the two
  colours a hovered or focused control shows, as if the pointer or the focus
  sits on it in one run and not the other. Done: the cause found (what the
  test reads that varies, guides/testing_a_gui.md, 6) and fixed at its source,
  so the painting is the same every run.
- **An app stopping under verify load on the build server.** In one full verify, four host
  tests (`the_more_card_hangs_on_its_tab_and_leaves_the_files_usable`, the canvas menu's and
  two of a canvas in a canvas) showed the session picker with "Workspace stopped: The app
  stopped responding.": a workspace step ran past `STEP_TIMEOUT` (10 s). The failing test used
  8.0 s of CPU in 35.9 s, 7.1 s of it system against 1.0 s user, where a passing run uses
  about 2 s with 0.3 s system: starved, by what looks like memory reclaim on a crowded worker,
  not hung. None failed in 120 runs under `stress` on a 4-core VM. A wait now names such a
  stop (guides/testing_a_gui.md, 6). Done: the build server runs host tests no more at once
  than its memory holds, and a full verify passes with none of them stopped.
- **A stack test, under a full suite's load.**
  `discarding_the_unsent_edits_of_a_block_demoted_mid_edit_leaves_nothing_of_it_kept`
  failed once in a full `./scripts/test //crates/be-host-stack:test`, and once in
  8 runs of the whole test binary (the server refused an edit: "not editable by
  this account"); it fails 1 in 40 alone. Done: the cause
  found (under the suite's load, or `stress` at more at a time) and fixed at
  its source, with a test that shows it. Not seen since the take ordering fix
  (`telling` in be-host-stack's lib.rs), which may be what it was: 0 of 600 runs
  alone (200 at 8 at a time, 400 at 16, on a 4-core VM, the harness run
  directly) and 8 of 8 runs of the whole test binary, 4 at a time.

- **A note made offline, once under the render-props branch's tests.**
  `a_note_made_while_a_device_is_offline_reaches_it_once_it_reconnects`
  failed once in a `./scripts/test //crates/be-host-tests:test` run and passed
  on the rerun; its output was not kept. It passed 280 of 280 under `stress` on
  a 4-core VM (8 at a time, with every app and with `--apart`, and
  `--latency 60`). Done: run it under `stress` until it fails, and fix the cause
  its output shows at its source, with a test that shows it.

- **Quick open's hit without its snippet, once under verify.**
  `quick_open_finds_a_word_typed_in_a_text_and_opens_it` timed out waiting for
  the snippet "ripen late" with its result row shown. It passed 460 of 460 under
  `stress` on a 4-core VM (8 at a time with every app, `--apart --latency 60`,
  and 14 at a time with `--latency 100`). A suspect: be-host-stack's search
  caches a snippet's text by block, key and head (`cached_text`), failures
  included, so a `search-text` that failed once (`NotSearched`, a type module
  busy or starting under load) leaves that hit's snippet empty until its head
  moves. Done: the cause found from a failing run's output and fixed at its
  source, with a test that shows it. The suspect is gone: a text that could not be
  read is no longer kept (`text_of` answers `Err`), though the hit shown then still
  has no snippet until its answer is shown again, when the mirror next moves.

- **A crash test that once never counted 11 after the restart.**
  `an_edit_to_a_block_made_editable_again_after_its_edits_were_discarded_lands_once_across_a_crash`
  (be-host-stack) hung once in 2000 local runs (16 at a time, the harness built once and run
  directly) at the `wait_for_count(block, 11)` after its restart, with nothing owed, undurable or
  draining. Whether it counted 1 (the edit lost) or 21 (ordered twice) was not recorded;
  `wait_for_count` now says what it last counted. Done: the cause found from that output and
  fixed at its source, with a test that shows it.
- **Edits typed after a demotion, once under load.**
  be-host-stack's `edits_typed_after_a_demotion_stay_discarded_once_the_block_is_editable_again`
  failed once in a whole-crate run (its `count_of` was not `Some(11)` after the flush, line 114)
  and passed 6 of 6 alone. Seen again later counting 21: the edit of 10 typed after the block
  was editable again counted twice, in a run where the replica was told of a head another
  device moved (`Replicas::moved`, not from this device) just before it reloaded. It did not
  fail in about 110 runs among whole-crate runs, 12 at a time on 4 cores. What was ruled out:
  the sharer's `grant` only appends a log record, so it moves no head; `moved` with
  `from_this_device` false means only that the server told the head (`moved_head`), which this
  device's own seal is too when the outbox, not the replica, published it. A count of 21 is
  what a three-way merge counts when its base is the head before the replica's own seal of the
  edit (1) while both sides hold the edit (11 each): `Then::FastForwardMerge` merges from
  `self.base`, so a head that descends from a seal of this session past the replica's base,
  but is not that seal (`sealed_here` answers `Resume::Sealed` only for the seal itself), would
  do it. Done: the cause found, from a rerun under the same load that keeps its output, and
  fixed at its source.
- **A root's Files child said to be opening, under load.**
  `be_root_in_place_of_the_hosts_ui_shows_its_signed_in_block_stack` paints "the block's editor
  is opening" over the Files panel in about 3 of 40 `stress --apart --parallel 8` runs, before
  and after the root's children's statuses were told again each pass (crates/be-host/src/root.rs,
  `serve_editors`). The host's own statuses for it go from opening to available (seen in a
  print), so the workspace app keeps or shows the old one: where a child's `error` is drawn, and
  whether a later status reaches it before the root says it owes nothing, is what to look at.
  `be_root_in_place_of_the_hosts_ui_shows_a_joined_dock` shows the same text over both its
  children, its joined dock never shown, in 4 of 30 runs on 7c707c052 and 3 of 30 after.
  Done: the cause found and fixed at its source.
- **The root in place of the host's UI, when verify runs a test again.**
  Six be-host-tests fail about once in a few verifies, each in verify's second run of a
  painting test whose paintings changed (buck/dev/test.bzl, `_again`), which reports "the
  test failed when run again" or a painting that differs and keeps the second run's log only
  in buck-out on the machine that ran verify: `be_root_in_place_of_the_hosts_ui_` +
  `shows_the_children_its_session_places`, `lands_a_block_dragged_from_the_files_on_a_canvas`,
  `shows_a_picker_a_canvas_places`, `draws_a_host_panel_the_workspace_places` (its painting),
  `lands_a_file_dropped_from_outside_on_a_canvas` and `opens_the_share_dialog_an_editor_asks_for`.
  None failed locally: 0 of 40 each under `stress --apart --parallel 6` on a 4-core, 15 GB VM
  (at 12 at a time the kernel kills hosts for memory, about 1.3 GB each, which is all those
  runs show). The seventh, `shows_an_artifacts_settings`, failed 1 of 40 there with "the
  painting is not settled" at the painting after Apply, while be-host made the image again:
  it then asked for a repaint every frame and did not count the work as busy. It passed 0 of
  120 once be-host counts an artifact being made again as busy (`own_busy`) and stopped
  asking, and 0 of 160 with only the busy count taken out again, so which change, if either,
  it was is not shown. What the CI logs of the branch show is only that the second run
  failed. Done: the next failure's second-run log read (from the buck-out of the verify
  that saw it, `paintings-again`), and its cause fixed at its source.
- **A replica waiting for its head's objects, under whole-crate load.**
  be-host-stack's `a_block_whose_replica_waits_for_its_heads_objects_does_not_export` failed
  in 6 of 8 batches that ran the whole crate once among about 500 runs, 12 at a time on 4
  cores ("the export failed as not available yet", its line 67), and passes alone. Done: the
  cause found and fixed at its source. A likely cause is fixed: the test asked for up to 10,000
  exports in a row until one came while the replica waited, so a read the server's going took
  longer to fail (under load) than those exports took ran them out. It now waits for the
  replica to wait (`Shared::not_yet`, test builds) and exports once. Neither failed in 201
  runs beside the whole crate, 12 at a time on 4 cores, before or after, so the next failure's
  output, if any, is what to read.
- **A paired device that stays loading its files.**
  `keep_hosting_outlives_the_editor_until_stop` timed out in 3 of 200 `stress` runs (8 at a
  time) before any hosting: a device just paired (`Approve`) stays on "Loading the files" and
  never shows `#file-tree.new`. Seen again in 3 of 160 runs at 8 at a time on 4 cores (the rest
  of that run's failures were the kernel killing hosts for memory: two hosts a run is too many
  at 8 at a time on a 15 GB machine, so use `--parallel 4` there). In one (run 72) the step
  timed out with no busy reason and drive said the device was in step: the Files pane's
  `#editor.loading` stayed while nothing was pending, so the file tree's editor waits on
  something `busy` does not count (`awaiting_content` counts only a link `attached` and
  `may_load`; check which of the two is false for the file tree's block then). In the other two
  the paired device's app "did not answer within 35 seconds". Done: the cause found from those
  runs' logs and fixed at its source.
- **A folder's mirror once under load.**
  be-host-stack's `a_folder_whose_share_is_taken_back_leaves_the_mirror_with_what_is_in_it`
  failed once in 1010 runs (202 tests five times, 12 at a time) and passed 40
  of 40 alone. Done: the cause found, from a rerun under the same load that
  keeps its output, and fixed at its source.
- **A paired device's tree item that never came.**
  `an_offline_device_says_a_block_it_never_opened_is_not_on_it_yet` timed out
  once under verify waiting 30 s for `TreeItem "Garden"`. The server's late
  `tree-advanced` (a change told after the follower read it, which left the
  tree untold for the rest of the connection) could cause it, but the wait
  never failed in 300 runs under `stress` (`--parallel 4 --latency 75`), before
  that fix or after it, so the fix is not credited with it. Done: a failure of
  that wait found under `stress` and its cause fixed at its source.
- **A text typed into right after it is made.** The same test times out at its
  `type 'Plant the tomatoes'` with "a block type module has yet to settle",
  1 to 2 runs in 100 under `stress` at `--latency 75`. Done: the module that
  never settles found and fixed at its source, and the test passes 300 runs at
  that latency. Not seen in 100 runs at 8 at a time and
  `--latency 75` on a 4-core VM after be-host-runtime counted an app starting for a
  view the host asked of it as busy.
- **The search index's test connecting, once under verify.** be-host-stack's
  `what_is_typed_is_found_through_the_workspaces_search_index` failed once in a
  full `./scripts/verify` after 304 s, connected: false and "connecting to the
  server timed out", waiting to reconnect; it passed alone in 2 s and in the
  verify rerun. Done: the cause found (the test's server under the build
  server's load, or a reconnect that never comes back) from a failing run's
  output and fixed at its source, with a test that shows it.
- **be-host-runtime's stopping apps, in parallel with other suites.**
  `a_panic_while_the_host_runs_an_app_stops_only_that_app` (its line 44) and
  `a_stopped_apps_view_keeps_the_place_it_is_shown_at` (line 27) each failed
  in targeted runs of several suites at once on the build server, and pass
  alone. One cause is fixed: with `RUST_BACKTRACE` set, each test's contained
  panic symbolized a backtrace of the whole debug harness (0.7 s, 300 MB), and
  96 at once failed 201 of 400 locally; a contained panic outside be-host now
  prints one line (`be_wasm_panic::contain`), 0 of 1000 after. The build server
  does not set `RUST_BACKTRACE`, so a failure there again has another cause.
  Done: if it recurs on the build server, what each waits on found from that
  run's output and made an explicit signal.
- **An edit waiting on a session whose lease holder switched organization.**
  Seen as "1 submitted, not yet numbered" on a view-state block (`editor-view`),
  in `players_carry_on_with_the_next_host_once_the_first_closes_the_world` and
  elsewhere, right after a device made or switched organization. One cause is
  fixed: an entry of the order sealed with a key this device did not hold yet
  was counted heard before it waited for its key, so it was passed over once the
  key arrived and the replica kept a gap that held back its own edit
  (guides/blocks/host.md, "A lost entry"; the be-block-type-host test
  `an_entry_sealed_with_a_key_not_yet_here_reaches_the_replica_once_it_arrives`).
  Two more that could hold back a session's events are fixed in
  `Connection::join`: a second join of a block on its way threw away what the
  first held and let its stale answer tell who hosted, and a join dropped
  unanswered held the block's events forever (the be-block-client tests
  `of_two_joins_of_one_block_on_their_way_only_the_newer_answers_for_the_session`
  and `a_join_dropped_unanswered_holds_none_of_its_sessions_events`).
  The host test itself never failed locally (0 of about 380 runs under
  `stress`, 50 to 300 ms of latency), so whether that was its only cause is not
  shown. Done: if it recurs, the failing run's host log read for a recorded
  error opening an entry, and that cause fixed at its source.

- **Keep hosting through a closed editor, under verify load.** be-host-tests'
  `keep_hosting_outlives_the_editor_until_stop` failed in 3 of 5 full verifies on one branch
  (and passed in 1 of 1 on its base, and alone every time), two ways: timed out at
  `wait not #dock.editors.menu.editor.keep-hosting` after reopening the closed Counter, and
  timed out busy, one publish of the Counter left in the outbox through every drain, the last
  `Diverged` (local and remote commits differ) with "object ... is nowhere to be found". Done:
  the cause found and fixed at its source, and the test passes 200 runs under `stress`. On
  568d72d49 it passed 220 of 220 (100 at 4 at a time, 120 at 6 with `--apart --latency 75`),
  and `players_carry_on_with_the_next_host_once_the_first_closes_the_world` 120 of 120 the
  second way. Ruled out for the first way: the phone claiming on a stale word that no one
  hosts as it reopens the Counter; with the phone's answers held from its close until after
  it reopens, it still stands by (its replica leaves the session as the tab closes). On
  b46be69e6 it passed 100 of 100 (40 at 4 at a time, 60 at 6 with `--apart --latency 75`), as
  did `players_carry_on_with_the_next_host_once_the_first_closes_the_world` and
  `typing_after_a_pause_undoes_as_its_own_step` (60 of 60 each, the same way), and
  `be_root_in_place_of_the_hosts_ui_shows_the_children_its_session_places`, `..._lands_a_block_dragged_from_the_files_on_a_canvas`
  and `..._shows_a_picker_a_canvas_places` (50 of 50 each, 6 at a time with `--apart`), which
  verify has seen fail too: their next failure's output is what to read.
  What CI kept (2026-12-01, every failed and cancelled CI run since 2026-11-24): this test never
  failed there. `typing_after_a_pause_undoes_as_its_own_step` failed once, on 16953dd63
  (2026-11-24 04:18), undoing both words in one step: 9082ac372 (an edit recorded for undo as
  relayed, not as its replica got to it) fixed that, and recording at the replica's clock again
  fails its test `edits_waiting_behind_a_merge_undo_as_made_not_as_handled`.
  `players_carry_on_with_the_next_host_once_the_first_closes_the_world` failed once, on
  c3e435616 (2026-11-24 15:46), the just-paired phone showing "Could not load organizations"
  ("the connection is gone: the connection closed"): 3badf3111 (account reads cut by a closing
  connection are asked again) fixed that. Neither failed in CI since. On 39055ed58: this test 0
  of 60 (5 at a time, `--apart --latency 75`), the typing test 0 of 160 (8 at a time,
  `--apart`, half with `--latency 75`), the players' test 0 of 60 (5 at a time, `--apart
  --latency 75`).

## 22. Headless runtime

- **A deployed `be` running apps.** Reading manifests and type modules from a
  deployed `be`'s release (checked against the `app-hashes.json` its
  `build-info.json` pins) and `be BLOCK host` have run only against apps staged
  beside a `be` built here, never a real deploy: only releases deployed after
  them name their `apps`. Done when a deployed `be` has read a block type and
  hosted a block from its release, or a test serves a release as the mirror does.

## 40. Windows desktop picking

Left from the Windows `--desktop` picker (crates/be-host-win32, guides/desktop/windows.md); none of it has run on real Windows yet:
- No test that the picker's rows are reachable by keyboard and what they announce.

## 43. Layering flakes

- Flake: be-host-tests `a_drag_across_an_empty_map_pans_it` failed once in verify and passed alone: the tile moved (101, 54) for a drag of (116, 63) and grew from 146 to 147, so the camera was likely still changing (a fit or zoom after load) when the drag began, or the drag lost part of its motion. Not reproduced: about 270 copies run 8 at a time beside `a_checklist_on_a_canvas_works_in_place_and_zooms_with_it` all passed (10 at a time overloads the worker). The checklist flake was the root owing no frame for what its host relayed an app (be-sdk-root's `State::relay`), now fixed; the map may have been the same, as its load also relays.


## 46. A terminal in a root on the web pastes twice

A page delivers Ctrl+V as a paste of its own (`host.paste-shortcut`), and the root's router
sends the app with the keyboard both the chord and `Input::Paste`. An app that takes the
clipboard's keys itself, a terminal, is meant to get only the chord, but be-host's `RootShell`
never calls `take_clipboard_keys` for it, so it hears both. Done: a root's shell says which
windows take the clipboard's keys, the router sends such a window the chord alone, and a page
test of a terminal's Ctrl+V sees one paste.

## 47. Two web instances granted the same files

On the web, each instance granted files has a files.js worker of its own, holding a sync access
handle on every file it opened (be-host's `web/files.js`), so a second live instance granted the
same name finds a file the first still holds busy (`EBUSY`), where natively both reach the one
directory (decisions/a_web_instances_capabilities_are_served_in_its_worker.md). Nothing grants
one name twice at once yet. Done: when something does, one files worker serves every instance
granted a name (or the handles are let go between calls), with a page test of two live instances
writing and reading the same file.

## 48. The network capability's loose ends

Left from serving `be3:capabilities`' `net` (plans/host_as_platform_adapter.md, steps 5a and 5b2):
- **A fetch cannot be cancelled.** An instance that drops a `fetch` it waits on leaves the request
  running to its end, natively and in the browser. Done: `Net::fetch` hands back a cancel handle,
  which the browser's shim answers with an `AbortController` and natively drops the request's
  task, and a test drops a fetch to a server that never answers and sees the server's connection
  close.
- **Nothing bounds what waits.** A socket's sends queued before it opens, and the messages it
  heard before the instance asked, grow without bound, and a request whose server never answers
  waits forever. Done: a bound on each queue (a send past it fails; a socket that hears past it
  ends), a timeout on a response, and tests of each.
- **`cookies` sends the page's.** In the browser a request with `cookies` sends the page's cookies
  for its origin (the gateway's credential among them), which is fine while plugins are trusted
  (decisions/plugins_are_trusted_for_now.md). Done: when they stop being trusted, revisited, with
  the credential granted to an instance only for the hosts it may reach.

## 49. A build that downloads only what it is asked for

`./scripts/buck build` downloads every target it builds, so a wide check (`//crates/X:`) costs
gigabytes unless the caller passes `-M none` (guides/buck2.md). `materializations =
deferred_skip_final_artifacts` in `.buckconfig` was tried and taken out: it also kept what BXL
scripts ensure off the disk, so verify's autofixes and paintings and buckify's generated facts were
never written. Done: the bootstrap passes `-M none` to `build` unless the command names `-M`,
`--materializations`, `--out` or `--show-output`, and the BXL calls (verify, buckify, `test
--update`) still download what they ensure; it reaches the scripts with the next bootstrap pin.

## 51. A view's accessibility tree that is not a tree on its own

An app describes each of its views as a tree of its own (`Frame::description`), cut out of one
beui document's tree by `window_tree_update` (a window: every view of an app is one) and
`escaped_tree_update` (a layer that escaped its window, which an anchored view shows), both in
beui-core's accessibility.rs. Each keeps the nodes of the update that are in its window or layer
(`Fragment::windows`, `Fragment::escaped`) under a window node whose children are the tree's
roots (`Fragment::window_roots`, `Fragment::escaped_roots`), and `window_tree_update` takes the
escaped roots out of the children it keeps. That holds only while the root of every window and
escaped layer is itself a node of the accessibility tree. When one is not described (an
overlay or window node with nothing to say, whose children are gathered into its parent's;
`escaped_access` finds no `entries` for it), its described descendants hang off a node of
another view's tree: that view's tree lists a child it never defines, and the layer's tree
defines nodes no one lists and names a root it does not hold. Seen: the canvas's Block menu
(`a_press_on_the_files_add_button_closes_a_canvas_menu_and_opens_theirs`), where the canvas's
view listed the menu's first node under its window node and the menu's view held it unlisted;
the Workspace, Files, Presentation and Desktop apps do the same with their menus and popups.
A raw AccessKit consumer panics on both (`pending_children`, `pending_nodes`).

The graft repairs both for now (be-sdk-app-host's `Graft::update` leaves out a child never
defined and a node neither in the tree nor anyone's child), and guides/apps/editor.md says so.

What each view should root: the nodes of its window or layer whose accessibility parent is in
another window or layer, or none, whether or not the window or layer node is described, listed
by the view's window node every frame (the window node is sent whole each frame, the rest as
changes). So beui's tree keeps, across frames, which described nodes root each window and layer
(`AccessibilityTree::parents` knows each node's parent; a node's window and layer are
`window_of` and `escape_holding`), and each view's tree leaves out of its nodes' children any
node another view's tree holds. Two smaller faults go with it: a view that gets its window
after the frame that described the whole tree (be-sdk-beui-platform matches windows after the
runner's frame) first describes it as changes only, so its first tree lacks every node that did
not change that frame; such a view should describe nothing until a frame that starts from the
whole tree, and likewise an anchored view whose layer is new to it.

Done: `Graft::update` refuses a child never defined and a node neither in the tree nor anyone's
child as it refuses the rest (`InvalidTree`), the repair and its words in editor.md go, and every
host test passes with the graft that strict (97 of them fail under it today).

## 52. Reloading a stopped app under be-host's own UI

Under be-host's own UI (`--own-ui`), an app that stopped shows why in each of its views
(`CrashNotice`, be-host's surfaces/notices.rs) with a Reload button, and Reload is the only way
back: a block of the app opened afterwards shows no editor at all, not even the notice.
- **Reload never settles.** The triangle stopped for a tree that is not one
  (`be_host_stops_an_app_that_describes_a_tree_that_is_not_one`), then Reload from its frame:
  it describes itself again, and the next step waits until it times out with "the app
  be3.triangle has an editor waiting for a block's content". The triangle reads no content
  (`Instance::connect` does nothing), so something in the restart (be-host-runtime's
  `Run::restart` and what the reopened editor is told) leaves its editor marked as waiting.
  Whether the mega tip without the app-isolation change hangs the same way was not checked
  directly; that change touches only what a stopped app describes, not its restart.
- **The Running Apps panel covers the frame.** A test that crashes the app from Running Apps
  (`#debug.apps.crash.be3.triangle`) to reach Reload another way finds the floating panel over
  the frame's Reload: Escape, a press outside it and choosing Apps again in the host menu leave
  it open, and both a press on Reload and drive's `a11y … click` on it ended with the Workspace
  crashed from the panel instead, so an action on the frame may reach the panel's buttons.

Done: a host test stops an app, reloads it from its frame and sees it describe itself and
settle; the panel closes as other popovers do and an action on a node under it reaches that
node; and a block of a stopped app opened afterwards shows the app's notice.

## 53. Whole-state edits splice each changed region

`Document::changes_to` splices a text (or rich text, or series) from where it and the state
wanted first differ to where they last differ (`diff.rs`, `splice`), so an edit that
changes two words far apart in a long text replaces everything between them: undo sees one
large change, and a concurrent edit that deletes anything in between refuses the whole edit.
Done: one splice per region that differs
(the regions a diff of the two gives), with a test that two changes far apart leave the text
between them untouched.

||||||| parent of 8b4fc46a8c (fix: an app's accessibility tree that is not a tree stops that app, not its host)

## 54. Catching panics in the accessibility adapters' platform callbacks

An app's tree reaches the platform only through be-sdk-app-host's `Graft`, which refuses or
repairs what AccessKit's consumer panics on (guides/apps/editor.md, Accessibility). As defense
in depth against a case it misses, a panic in AccessKit could stop the screen reader's view of
the window rather than the host. That cannot be done from be-host's side: the panics happen in
callbacks the platform makes into AccessKit's adapters, not under be-host's calls. These are
`accesskit_windows`' UI Automation COM methods (`IRawElementProviderSimple`, the fragment and
text pattern providers, and `ITextRangeProvider`'s methods), `accesskit_unix`'s AT-SPI D-Bus
interfaces served on zbus's executor, `accesskit_macos`' NSAccessibility methods, and
`accesskit_android`'s JNI entry points (`populate_node_info`, `traverse_text`, actions). A panic
unwinding out of their `extern "system"`/`extern "C"` functions aborts the process, and a
`catch_unwind` around be-host's `update_if_active` covers only the update path.

Done: the adapters are vendored with each platform callback's body wrapped in
`catch_unwind(AssertUnwindSafe(..))`, answering the platform's "element not available" error
(`UIA_E_ELEMENTNOTAVAILABLE`, a D-Bus error, `nil`, a null or false over JNI). After a caught
panic the adapter's tree is treated as poisoned: it answers nothing more until the next whole
update (`TreeUpdate::tree` set, which be-host sends when it resets accessibility), since the
consumer's state may have been left mid-change. A test makes the consumer panic in a callback
and sees the host keep running, the callback answer the error, and the tree answer again after
a whole update. Kept small enough to carry across AccessKit upgrades, or offered upstream.

## 55. Flaky tests seen while landing #1015

- **A keystroke into a text, about 1 run in 20.** be-host-tests'
  `a_keystroke_into_a_text_settles_in_five_frames_or_fewer` failed about 5% of full verifies,
  three times in the last week of #1015, and passes alone. Done: the frames it waits on
  counted from a failing run's output, the cause fixed at its source, and 100 runs under
  `stress` pass.
- **panic_guard's contained panic.** be-host-base's `panic_guard` keeps the last panic in one
  process-wide `LAST_PANIC`, and its test reads it with `take()`. Another test in the crate that
  panics on purpose (`#[should_panic]`, e.g. be-host-stack's
  `the_stack_publishes_only_the_watches_listed_as_its_own`) can fill or empty it in parallel.
  Done: the test peeks at a panic it caused itself (a per-thread slot, or the message it
  raised), so no other test's panic reaches it.
- **be-sdk's waiting poll on wasm.** `a_waiting_poll_settles_a_map_made_after_one_that_failed`
  failed once in a full verify on wasm ("a waiting poll settles every map pending") and passes
  alone. Done: the map left pending found and fixed, with the test passing 400 runs on wasm.
- **An idle text stepping the root.** `an_idle_text_steps_the_root_once_a_frame` failed under
  verify load; it passed 50 of 50 on its own. Done: a failing run's frames compared with an
  idle one's, the extra pass found and fixed, and 100 runs under `stress` pass.

## 56. Replicas and keys

- **A replica's online flag lags its connection.** After a reconnect, a `Peer` replica reports
  itself offline for a while after its connection is back. Done: the flag follows the
  connection's state as it changes, with a test that reconnects and sees it online in the
  same settle.
- **A diverged replica's journaled edits after it closes.** Decided: keep them, give them again,
  and make them a conflict where they no longer apply. Today a replica that has diverged (or
  whose seal cannot merge) keeps its journaled, unsealed edits only in the device journal when
  it closes, and reopening online passes them over because the server has a journal. Done: on
  close they go somewhere durable (the device journal or a kept submission); reopening offers
  them again even online; edits that no longer apply become a conflict record
  (guides/blocks/version_control.md), with a be-block-type-host test that makes a replica
  really diverge.
- **An administrator's new phrase and a member's write.** A member's write that races an
  administrator setting a new phrase can be sealed under the key being replaced. Done: the race
  shown by a test and closed, or shown harmless with the reason written in guides/blocks/keys.md.

## 57. Server and test API

- **A mailbox target for a client's own letters.** A client that sends a letter on its own (not
  answering one) has no mailbox target of its own to send to. Done: a target for it in the
  server's mailbox API, used by the callers that work around it today.
- **`Editor::until_taken`.** Tests that wait for a dragged or carried item to be taken poll the
  editor by hand. Done: a be-sdk-test helper that waits on the take as an explicit signal, used
  by those tests.

## 58. Dependencies and tools

- **The bootstrap pin's leftovers.** `scripts/internal/pins` keeps a comment above
  `bootstrap_from='cargo'` that CI's bootstrap pin does not remove with the line, and still
  mentions the lfs.pfg.pw mirror and the old buck2 and cargo pins only old bootstrap releases
  read. Done: the comment goes with the line (or reads as documentation of an optional line),
  and the stale lines go once the new bootstrap is pinned.
- **The direct-download lint is easy to miss.** `direct_downloads` (crates/be-tool-bootstrap,
  `deps.rs`) scans only `BUCK` and `*.bzl` under buck/, crates/ and third-party/, and only a
  call on one line. Done: it scans every BUCK and `.bzl` outside `buck-out` and `.git`, and
  matches a rule named on one line and called on the next.
- **A key in a cloud session.** `be_lib_prompt::Saved::require` fails in a cloud session where
  the proxy injects the real key. Done: its message says to set the variable to any value
  there (`BE3_DEPS_STORAGE_KEY=proxy-injected`), as guides/dependencies.md does.
- **`~/.config/be3`'s permissions.** `save_private` writes its files 0600 but makes the
  directory with default permissions. Done: the directory is made 0700.
- **The CDN's error paths.** `./scripts/deps check` and `mirror` have no tests of a failed
  upload, a 404, or another error. Done: those paths tested against a fake storage zone.
- **be-host's Android library.** A builder saw `//crates/be-host`'s `android_arm64` cdylib fail
  to find `be_wasm_root_api`; verify does not build it. Done: `./scripts/buck build
  //crates/be-host:android` builds, and if it does not, fixed.

## 59. Audits

- **Crypto for simplicity and security.** Read the block stack's cryptography (be-block-keys,
  sealing, signed access, escrow, pairing) for anything that could be simpler or is unsafe:
  parallel ways to do one thing, hand-rolled constructions where a standard one fits, keys used
  for two purposes, missing domain separation. Done: findings fixed or written as backlog
  items, and guides/blocks/keys.md current.
