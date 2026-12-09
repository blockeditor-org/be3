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

- **A deployed `be` running apps.** Reading manifests and type modules from a
  deployed `be`'s release (checked against the `app-hashes.json` its
  `build-info.json` pins) and `be BLOCK host` have run only against apps staged
  beside a `be` built here, never a real deploy: only releases deployed after
  them name their `apps`. Done when a deployed `be` has read a block type and
  hosted a block from its release, or a test serves a release as the mirror does.

## 40. The desktop picker by keyboard

The desktop app's picker (be-app-desktop's root/picker.rs, offered on a host that picks which
windows show, as the Windows host's `--desktop` does) has no test that its rows are reachable
by keyboard and what they announce. Done when: a be-app-desktop test, with a pickable list published
as `PickableWindowsWatch`, moves through the picker's rows by keyboard and checks what each
announces in its accessibility tree.

## 46. A terminal in a root on the web pastes twice

A page delivers Ctrl+V as a paste of its own (`host.paste-shortcut`, be-sdk-root's
`set_paste_shortcut`), and the root's router sends the app with the keyboard both the chord and
that paste. A window that takes the clipboard's keys itself (`window-requests.clipboard-keys`, a
terminal's) is meant to get only the chord, as `Embedded::paste_shortcut` already does where the
root reads the paste, but the page's own paste reaches it too. Done when: the root (be-sdk-root's
`forward`, or the page through be-host's `RootShell`) sends such a window the chord alone, and a
page test of a terminal's Ctrl+V sees one paste.

## 47. Two web instances granted the same files

On the web, each instance granted files has a files.js worker of its own, holding a sync access
handle on every file it opened (be-host's `web/files.js`), so a second live instance granted the
same name finds a file the first still holds busy (`EBUSY`), where natively both reach the one
directory (decisions/a_web_instances_capabilities_are_served_in_its_worker.md). Parked until
something grants one name twice at once; nothing does yet. Done when: one files worker serves every instance
granted a name (or the handles are let go between calls), with a page test of two live instances
writing and reading the same file.

## 48. The network capability's loose ends

Left in `be3:capabilities`' `net` (be-wasm-capabilities-api, its host's `host::Net`, served
natively by be-wasm-capabilities-host and in the browser by be-wasm-capabilities-shim):
- **A fetch cannot be cancelled.** An instance that drops a `fetch` it waits on leaves the request
  running to its end, natively and in the browser. Done when: `host::Net::fetch` hands back a cancel handle,
  which the browser's shim answers with an `AbortController` and natively drops the request's
  task, and a test drops a fetch to a server that never answers and sees the server's connection
  close.
- **Nothing bounds what waits.** A socket's sends queued before it opens, and the messages it
  heard before the instance asked, grow without bound, and a request whose server never answers
  waits forever. Done when: a bound on each queue (a send past it fails; a socket that hears past it
  ends), a timeout on a response, and tests of each.
- **`cookies` sends the page's.** In the browser a request with `cookies` sends the page's cookies
  for its origin (the gateway's credential among them), which is fine while plugins are trusted
  (decisions/plugins_are_trusted_for_now.md). Parked until plugins stop being trusted. Done when:
  the credential granted to an instance only for the hosts it may reach.

## 49. A build that downloads only what it is asked for

`./scripts/buck build` downloads every target it builds, so a wide check (`//crates/X:`) costs
gigabytes unless the caller passes `-M none` (guides/buck2.md). `materializations =
deferred_skip_final_artifacts` in `.buckconfig` was tried and taken out: it also kept what BXL
scripts ensure off the disk, so verify's autofixes and paintings and buckify's generated facts were
never written. Done when: the bootstrap passes `-M none` to `build` unless the command names `-M`,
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

Done when: `Graft::update` refuses a child never defined and a node neither in the tree nor anyone's
child as it refuses the rest (`InvalidTree`), the repair and its words in editor.md go, and every
host test passes with the graft that strict.

## 52. Reloading a stopped app under the root

An app that stops once it ran ends the root's session, and the root starts it again from the
session notice's Reload (`session.crashed.reload`, be-root's guest/session.rs), which lets go of
the instance and spawns the block's editor anew; no test presses it. be-host-runtime's in-place
restart (`Runtime::restart`, which calls be-sdk-app-host's `Run::restart`) is left with one
caller, `replace_gpu`. Under be-host's old UI, an in-place restart of the triangle after it
stopped left its editor marked as waiting ("the app be3.triangle has an editor waiting for a
block's content") though the triangle reads no content; nothing shows whether `Run::restart`
still does.
1. Done when: a host test (crates/be-host-tests) stops the session's app, starts it again from the
   root (Reload on its notice, or keeping the session in the picker), and sees it describe itself
   again and settle.
2. Done when: a be-host-runtime test restarts a running app as `replace_gpu` does and sees its open
   editors settle rather than wait for content, fixed in `Run::restart` or the runtime if not.

## 53. Whole-state edits splice each changed region

`Document::changes_to` splices a text (or rich text, or series) from where it and the state
wanted first differ to where they last differ (be-block-model's `diff.rs`, `splice`), so an
edit that changes two words far apart in a long text replaces everything between them: undo
sees one large change, and a concurrent edit that deletes anything in between refuses the whole
edit. Done when: one splice per region that differs (the regions a diff of the two gives), with a
test that two changes far apart leave the text between them untouched.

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
  (guides/blocks/version_control.md), with a be-block-type-host test that makes a replica
  really diverge.
- **An administrator's new phrase and a member's write.** A member's write that races an
  administrator setting a new phrase can be sealed under the key being replaced. Done when: the race
  shown by a test and closed, or shown harmless with the reason written in guides/blocks/keys.md.

## 57. Server and test API

- **A mailbox target for a client's own letters.** A client that sends a letter on its own (not
  answering one) has no mailbox target of its own to send to. Done when: a target for it in the
  server's mailbox API, used by the callers that work around it today.
- **Waiting for a take.** Tests that wait for a dragged or carried item to be taken poll the
  editor by hand. Done when: a `BeuiTest` helper in be-sdk-test that waits on the take as an explicit
  signal, used by those tests.

## 58. Dependencies and tools

- **The bootstrap pin's leftovers.** `scripts/internal/pins` still holds `buck2_version`,
  `cargo_version` and the cargo sizes, and mentions the lfs.pfg.pw mirror, though
  crates/be-tool-bootstrap now reads buck2 and cargo from third-party/dependencies.json
  (`deps::version`, `deps::locked`) and scripts/internal/bootstrap.sh reads only the bootstrap's
  own lines and `bootstrap_from`. Done when: those lines and their comments go, once the pinned
  bootstrap release is one that does not read them.
- **The direct-download lint is easy to miss.** `direct_downloads` (crates/be-tool-bootstrap,
  `deps.rs`) scans only `BUCK` and `*.bzl` under buck/, crates/ and third-party/, and only a
  call on one line. Done when: it scans every BUCK and `.bzl` outside `buck-out` and `.git`, and
  matches a rule named on one line and called on the next.
- **A key in a cloud session.** `be_lib_prompt::Saved::require` fails in a cloud session where
  the proxy injects the real key. Done when: its message says to set the variable to any value
  there (`BE3_DEPS_STORAGE_KEY=proxy-injected`), as guides/dependencies.md does.
- **`~/.config/be3`'s permissions.** `save_private` writes its files 0600 but makes the
  directory with default permissions. Done when: the directory is made 0700.
- **The CDN's error paths.** `./scripts/deps check` and `mirror` have no tests of a failed
  upload, a 404, or another error. Done when: those paths tested against a fake storage zone.

## 59. Audits

- **Crypto as small and simple as it can be.** None of the block stack's cryptography
  (be-block-keys, sealing, signed access, escrow, pairing) has been reviewed yet; it is made as
  small and simple as it can be before it is frozen and properly reviewed, so this is ordinary
  simplification work. Look for parallel ways to do one thing, hand-rolled constructions where a
  standard one fits, keys used for two purposes and missing domain separation, and fix what is
  unsafe along the way. Done when: findings fixed or written as backlog items, and
  guides/blocks/keys.md current.

## 60. Flaky host tests

Each fails a whole `./scripts/verify` when it flakes.

- **`an_instance_that_stops_keeps_no_opening_waiting`** (crates/be-host-runtime). It hung a
  verify in December 2026 for the whole 300 s with 0.1 s of CPU, so something waited on a wake
  that never came, and passed on the next verify. Done when: the wake it waits on is found, and
  the test passes 200 runs.
- **`a_deleted_database_row_is_no_longer_found`** (crates/be-host-stack). It failed a verify in
  December 2026, the stack making no progress for 60 s toward finding "roof" with nothing owed
  or loading, and passed in 0.3 s alone. Done when: what it waits on is found, and the test passes
  200 runs.
- **`a_reader_without_edit_keeps_its_thumbnail_on_this_device_alone`** (crates/be-host-stack).
  It failed a verify in December 2026 and passed alone. Done when: what it waits on is found, and
  the test passes 200 runs.
- **`an_edit_made_offline_is_lacking_until_the_drain_publishes_it`** (crates/be-host-stack). It
  failed a verify in December 2026 at line 43, `count_of(block)` being `Some(2)` where `Some(5)` was
  expected right after the editor's mirror stopped lacking: it seems to read the server's count
  before the server applied what the drain sent. Done when: it waits on the server having
  applied the drain, and passes 200 runs.
- **`be_root_applies_an_artifacts_settings`** and **`be_root_keeps_an_artifacts_settings`**
  (crates/be-host-tests, `:test-shared-image+infinite-canvas-1`). In December 2026 a verify
  painted their shape 75 (between (261, 167) and (839, 669)) a pixel apart from the accepted
  painting, and apart again on the second run. Done when: what places it a pixel differently
  is found and the paintings hold over 100 runs.
- **`every_seal_of_the_order_made_on_the_journals_base_trims_it`** (crates/be-host-stack). It
  failed once in a full run in December 2026 and passed on a rerun. Done when: what it waits on is
  found, and it passes 200 runs.
- **`a_seal_made_while_a_join_holding_kept_edits_is_held_lands_each_edit_once`**
  (crates/be-host-stack). It failed a verify in December 2026, never reaching "sealed what the
  made-up session held" (no progress for 60 s, nothing owed, connected), and passed in 0.8 s alone.
  Done when: what it waits on is found, and the test passes 200 runs.
- **`a_device_that_cannot_reach_its_server_opens_its_files_and_edits_at_once`**
  (crates/be-host-tests). It failed a verify in December 2026 with "the program stayed open when
  asked to close", be-host's log ending at "closing asks the root, which counts what is
  unsaved", and passed on reruns. The keystroke test's stressed runs show the same residual. Done
  when: what the close waits on is found, and the test passes 100 stressed runs.
- **`:root-shown-again-web-host-test`'s `drive synced`** (crates/be-host web-test). In December
  2026 it timed out in 2 of 9 fresh runs with the workspace block (type 776f726b…) holding one
  edit "submitted, not yet numbered": it held the lease, owed no seal, was not journaled, had
  nothing in the outbox and no error. A console trace in the path hides it (0 in 13 runs with
  every step between the page and its workers traced, 0 in 10 with the instance's submits, their
  answers and the sequenced entries it heard traced, every online submit answered `Held` and the
  answer reaching the module), so it is a race in timing; the suspect is the replica's own entry
  arriving while it joins or reopens (parked while `joining`, or answered for an epoch it no
  longer has). Done when: an in-memory trace of the replica's last events, dumped only by drive's
  busy reason once `synced` waits past its usual time, names what it waited on, and the test
  passes 30 fresh runs (`./scripts/test` serves a passing run from the cache, so each needs a new
  input).

- **`keys_sent_to_a_terminal_host_standing_by_reach_the_one_that_writes`** (crates/be-tool-cli,
  `terminal.rs:233`). It failed a verify in December 2026 with "the viewer never read what the
  host standing by passed on; it is Some(1) with the holder Some(2)", and passed on a rerun.
  Done when: what the viewer misses is found, and the test passes 200 runs.
- **`root-push-web-host-test`** (crates/be-host,
  `a_push_shows_who_wrote_what_where_once_and_signing_out_forgets_its_endpoint.mjs`). It failed 1
  of 5 fresh runs in December 2026 with "page.evaluate: Target crashed" in the settle of Ada's
  page's setup (`ready`), while Dev's page was open, before any press. Done when: why the
  browser's page crashes is found (memory under two pages, or the page itself), and the test
  passes 20 fresh runs.
- **Pressing without settling first under the root on the page**
  (`a_push_shows_who_wrote_what_where_once_and_signing_out_forgets_its_endpoint.mjs`). With
  `press` only waiting for its target before the click, 2 of 4 fresh runs failed in December
  2026: once the click on `ListBoxOption "Chat"` after `#picker.more` closed the picker without
  the name dialog, and once Dev's page, opened again after `close()`, showed "Choose an account
  to continue." in place of the workspace. The script settles before each press again. Done when:
  what a settle waited for that `busy` does not count is found (the picker placing its options,
  what the stack keeps of the session it opened before the page closes), and the script presses
  without settling over 20 fresh runs.
## 61. Ops, awaited and standing

Left from awaited and standing ops (guides/test_host.md, Settled, from the executor;
be-wasm-interface, be-wasm-ops-bindgen):
- A resource named `*Watch` (`-watch` in WIT) without a watch's shape quietly counts its `next`
  as awaited. Done when: `watched()` in both refuses such a resource with a compile error.
- be-wasm-ops-bindgen's `standing: [...]` accepts a constructor or a watch's `next`, which
  `#[interface]`'s `#[standing]` refuses, and names a function by `interface#function` without
  its package, so two packages' same-named interfaces both match. Done when: both refused or
  keyed by package, as the macro does.
- The test that every relayed method is in the shared table (be-host-base's list) finds bindgen
  worlds by a hard-coded list of package prefixes (`be3:sandbox/`, `be3:capabilities/net#`,
  `be3:capabilities/timers#`), so a new bindgen world relayed on a channel would default to
  awaited unnoticed, and a standing method of it would hold be-host busy as "method 0x…". Done
  when: the test lists every bindgen world whose WIT is not `local` from the worlds themselves.

## 62. The frame clock under granted instances

Left from plans/host_as_platform_adapter.md's step 2 (be-wasm-host's `Clock`):
- A guest's `thread::sleep` (`poll_oneoff` in be-wasm-host's `wasi.rs`) waits on real time while
  its clock reads the held one. Done when: an absolute monotonic wait under a held clock returns
  once the clock is held past it, with a test.
- `Clock::now` locks a mutex on every WASI clock read, against the firing thread. Done when:
  measured, and atomics used if a guest reading the clock in a loop shows it.
- `Server::for_type_modules` builds a `Clock` it never uses, and be-wasm-sandbox-host's web
  `milliseconds()` reads the clock twice. Done when: the clock is the root's server's alone, and
  the web reads one instant.

## 63. Children under the root

Left from plans/host_as_platform_adapter.md's step 12 (be-sdk-root's `children.rs`):
- `Child::shows_frame` reads the `up` cached at the last settle, which `reconcile` now carries
  over; `layer` is still reset there until `tell_all`. Done when: `shows_frame` reads the child's
  hosted app directly and `layer` carries over too, or a test shows why not.
- No test at `Children::layers`' level holds that a passive child above its placer is hit nowhere
  and an active one keeps its occluders' cut-outs, which `layers` silently undid before. Done when:
  such a test.
- The inner canvas's tool bar is built twice across a joined dock's hand-over
  (`a_canvas_in_a_canvas_*`), and both builds write one `size`: the first (`build_bar_panel` for
  the outer dock's foreign bar, kept in beui-dock-host's `KeepAlive` as `Held::Bar`) loses its
  place as the outer canvas's tab windows close and is never placed or disposed again, while the
  second comes through beui-dock's `place_foreign` or the bars link (hosting.rs's `DockBodies`).
  The first's `measure(pill)` reads none and sets the size to zero for a frame, which
  be-app-infinite-canvas's `toolbar.rs` guards by keeping the last size. Fixes, likeliest first:
  (a) a foreign bar keeps its one built panel across the hand-over; (b) a `Held::Bar` panel no
  longer declared leaves the `KeepAlive`; (c) a kept, unshown panel's effects pause
  (`provide_kept_shown` only advises). Done when: fixed, the guard deleted, and a test of two
  joined `Docking`s where the outer closes one `DockedTabs`' windows finds the inner bar built
  once and measured throughout.
- `Embedded::dismissing` loses an editor only on `HandlesDismiss(false)`. Done when: pruned as the
  editor closes, as the other per-editor maps are.
- be-lib-layers' `WindowLayers::placed_at` builds a `Vec` of every placer on each pointer move,
  where `hit` takes only the first. Done when: an allocation-free `topmost(at)` for `hit` and a
  `placers(id)` iterator for drive's `hit` and `over`.
- A surface that holds a press without the keyboard (a window under Super+drag) hears a modifier
  change only at its next press, release or wheel, in be-lib-input-router as in be-host's
  `Replay`. Done when: decided, and held pointer moves restate too if so.
- drive's `hit` under a root reads the layers only, not the claims, cameras and captures the router
  weighs. Done when: it runs the root's `Router` hit read-only and answers what a press reaches.
- With `BEUI_RENDERER=none`, `a_new_image_asks_for_its_file_in_the_image_editors_own_dialog`
  paints the image dialog at the picker card's earlier height after the card grows, though its
  tree and layers are right (with a GPU it paints whole). Done when: the no-GPU painting follows a
  resize, and the test runs under the root (plans/host_as_platform_adapter.md step 14).

## 64. The stack's state across the root

Left from the native switch to the stack's instance (plans/host_as_platform_adapter.md; be-sdk-root's `stack.rs`, be-host's `root.rs`):
- `reach_through` tells a newly reached instance `Lifecycle::Hurried` from a task of its own, which
  can land after an `Unhurried` `relay_lifecycle` relayed meanwhile, leaving the instance hurried.
  Done when: both are sent from one task, in order, with a test.
- While the root moves from be-host's stack to the instance, it keeps answering that it reaches
  be-host's own until the instance first answers. Done when: the relay answers the instance as
  busy and unsynced ("has yet to say") from the moment it reaches it.
- `in_step_due` moves a stopped clock to the earliest of every granted sleep
  (`Root::pending_sleeps`), editors' timers included, not only the stack's in-step work. Done when:
  the stack's instance names its own next due work, and `synced` steps only to that.

## 65. The server requests the block client awaits

Left from the requests the block client awaits (guides/test_host.md, Settled, from the
executor; be-block-client, be-host-stack):
- A connection is declared lost on real time (`ANSWER_WAIT` + `PONG_WAIT`, about 25 s), so
  `a_request_on_a_connection_that_silently_drops_holds_settle_until_it_is_declared_lost` waits
  that long each run. Done when: the client's clock in be-host follows the frame clock, and the
  test moves it past the wait with drive.
- `Connection::join` asks for a session on the `net::Peer` below the counting `Caller`, so
  `settle` does not wait for a hosted block's join. Done when: it is counted, or
  guides/blocks/client.md says why not.
- Reads after some pushes are still counted though they read whole things again (`MailboxChanged`
  to `account_notices` and `contacts`, `MutesChanged` to `mutes`, `Roots` to `owner_offers`,
  `KeysChanged` to `relearn_locked`): harmless while the server answers, but each holds `settle`
  until a silent connection is declared lost. Done when: wrapped in `out_of_step` where defined.
- `Graph::loading` stays a hand-written busy reason. Done when: a first listing is counted as an
  awaited request and `loading` keeps only "wanted but not yet taken", or shown to need more.

## 66. Closing through the root

Left from closing under the root (plans/host_as_platform_adapter.md; be-host's `closing.rs`, the
stack's `editor-asks`):
- Under the root, `ask_close` counts the stack's instance's `saving.unsaved` with no flush, so an
  edit still on its way from an editor to the instance, or newer than the last count, is missed.
  Done when: forwarded edits reach the instance before the count (ordered or drained).
- In a login session with programs open, a close logs out without asking about unsaved changes
  (power's `exit()` skips the question), where one with no programs asks. Done when: both ask.
- beui-platform-web's `beforeunload` (`web.rs`) lets the page unload unasked when the runner is
  borrowed as it fires. Done when: it prevents the unload then.
- No host test closes through drive with a root running and something unsaved. Done when: one
  answers the root's discard question and sees be-host exit.
- `Root::stop_instance` is only used by a test: the host opens no editor in the root's apps since
  the stack's instance does (`relay_broken` went with `host.forwarded`). Done when: it and its
  test are gone, or something of the host's stops an instance again.

## 67. Rounds

Left from rounds and the root under them (guides/test_host.md, Rounds; be-sim,
be-wasm-guest-host's `thread`, be-wasm-root-host's `sim`):
- The root's host calls outside `frame` (`Root::input` and the rest) are not run under `paced`, so
  an instance the root spawns from one of them runs unpaced. Done when: every call into the root
  under `sim` is paced, with a test.
- `Rounds::round() -> usize` and `Pacer::round() -> Result<bool, String>` share a name and mean
  different things. Done when: one is renamed (the trait's to `step_round`, say).
- `Stepped.joined` is recorded but read by nothing. Done when: read by Seeds, or removed.
- A paced GPU's poll breaks out, with a log line, after a waiting pass that changed nothing, and
  the completion then lands whenever it finishes. No test reaches that path. Done when: a test
  reaches it, and under `sim` it fails the step rather than logging.
- be-sim's `net::Echo` serves one be-wasm-sandbox-host test and gives be-sim its dependency on
  be-wasm-capabilities-api. Done when: it moves into that test, or goes once the server in process
  answers there.
- be-sim-host's trace test asserts the stack's instance stepped, not the triangle the root embeds.
  Done when: it asserts both.
- be-sim-host's account test finds the account in the bytes of `accounts.sqlite3`, which ties it
  to the storage format. Done when: it reads the account through the stack, as the root does.


## 68. The server in process

Left from the server in process (guides/test_host.md, The server inside; be-server's
`listen` and `outside`, be-sim's `Polled`, be-host-server's `Transport::Memory`):
- The connection loop's `select!` is `biased;`, so pushes always beat a client's arriving frames:
  a client flooding requests waits behind every push. Done when: the two alternate by a counter,
  still in a fixed order, with a test.
- hyper's automatic `Date` header reads the wall clock, so a handshake's answer differs between
  runs. Done when: it is off, or stamped from the server's `Outside`.
- `std::time::Instant::now` reads ignore the virtual clock: `sessions.rs`' host-message bucket
  (several devices in one process need it), `http.rs`' idle times, `store/codes.rs`,
  `store/login_links.rs`, `store/passkeys.rs` and `oidc.rs`. Done when: each reads
  `tokio::time::Instant`.
- `outside::current()` falls back to the system's outside a store job, silently, so async code
  calling a function that reads it draws from the system even on a seeded server. Done when: a
  `debug_assert` catches a read outside a job on a seeded server.
- `testing::Server::block_on` under `Transport::Memory` uses `Handle::block_on`, which drives no
  task: a call can hang if a server task holds the database's lock when the polls stopped.
  Done when: it runs through the polled runtime (`Polled::run`), or the case is shown impossible.
- `Polled::advance_to` fires every timer due within a jump at its end, not each at its own
  moment, and a timer that falls due during the final park waits for the next settle. Done when:
  it steps from timer to timer, with a test.

## 69. The root's editors, served from be-host-blocks

Left from the native switch's pieces (plans/host_as_platform_adapter.md; be-host-blocks' `dialogs`,
`artifacts`, `child_status`; be-host's `editors.rs`):
- `dialogs::exporting` moves on to the next app when a type's first editor lacks the exporter,
  where `artifacts::artifact_editor` fails. Done when: one rule for both.
- be-host's artifact error says "these blocks are not exported as …" without the type's display
  name (`artifacts.rs`). Done when: it names the type again.
- `EditorRegistry::accepting`, `exporting` and `artifact_editor` are one-line wrappers of
  be-host-blocks. Done when: callers call be-host-blocks, or they go with be-host's own UI.
- `be_host_runtime::PickerRequest` has `be_sdk_api::OpenPicker`'s fields, and `open_editor` copies
  one into the other. Done when: one type.
- be-host's creation commit keeps the first `CommitChild` of a batch rather than the last. Done
  when: the last, as the instance does, or one shared rule.
- be-root's `run_stack` respawns an instance that ran 30 s or more; nothing can stop the instance
  from a host test. Done when: a be-sdk-root-testing key makes the instance trap, and a host
  test sees one respawn.
- `creations::Templates::of` leaks each template's id and name (`Box::leak`) every time the apps
  staged change, since `InstanceRole::Creation` names its template by `&'static str`. Have the
  role take an `Arc<str>` and drop the leak.
- `children::pictures`' `PICTURES` is one thread-local settled per `Children::settle`, so two
  trees settled in one frame would withdraw each other's pictures. Done when: `Embedding` owns
  it, or it settles once per root frame.
- When a session ends or fails, its offered pictures and kept pixels linger until the next
  settle. Done when: they go with it.
- A stale `offer-picture` answer can mark an image named again as offered. Done when: each offer
  carries a generation the answer must match.
- The web answers every `offer-picture` with none, a round trip per present. Done when: the root
  knows whether its host passes pictures and asks only where it does.

## 70. Android under the root

Left from plans/host_as_platform_adapter.md's step 7 (be-host's `main.rs`, `root.rs`,
`android_activity.rs`, `MainActivity.java`):
- `MainActivity` holds the splash screen until the root's first frame shows a layer, with no
  ceiling: a root that loads but never shows one keeps it up for good. Done when: the hold ends
  after a bound too, or a test shows the root always shows a layer or stops.
- `on_activity` reads ndk_context's activity without beui-platform-android's `ACTIVITY` lock (as
  `android_push` did before it). Done when: the platform hands out a cloned `Global` of the
  activity under that lock, and `on_activity` takes it.
- If the activity is recreated before the root's first frame, `rootShown()` invalidates whichever
  activity ndk_context holds, possibly the old one, so the new activity's pre-draw hold may wait
  for an unrelated redraw. Done when: the release reaches the current activity.

## 73. A replica cut off before its late join shows nothing it keeps as sending

A replica that opened on what this device held because its join was still out past
`EARLY_OPEN` (be-block-type-host's `join_later`) and whose connection then goes, before the join
answers, keeps what an editor appends but never tells the editor it is kept: the editor shows no
message as sending until it reconnects. Seen in
`a_chat_message_refused_as_the_outbox_drains_shows_as_not_sent_in_the_open_chat` under load,
which now waits for the join first (`Shared::joined`). Done when: a be-host-stack test that cuts
the connection while a late join is out sees an append reported as kept at once.

## 74. A device whose clock runs ahead of its server opens no workspace, and says nothing

A device in process whose wall clock read eight months past its server's opened no workspace:
be-root showed only its menu button, with nothing busy, out of step or shown as an error (found
moving the host tests in process, when be-sim-host's
server started at 2025-06 and the device at 2026-03). Done when: what refuses it is found, and a
device whose clock is far off its server's either opens its workspace or says why it cannot.

## 75. A checkout's copy names the block it was copied from

A checkout's copy reuses the original's manifest, whose nodes name blocks by their local ids, and
`Peer::references_of` adds those to the commit's own references through the graph's resolver
(`resolve_through_graph`), which maps one to its copy only once the graph holds the copy
(`Graph::to_real`): read before then, the copy lists the original beside its copy. Any content
saved in nodes that reference blocks (a model document a replica published) meets it; content a
block is made of is written whole, unless it reuses a part, so a block just made does not.
be-host-stack's `a_second_checkout_copies_the_tree_under_the_same_local_ids` failed twice in
December 2026 while blocks were made in parts. Done when: a copy's references never name the
original, and that test passes 200 runs with the folder made in parts.

## 76. A device's first settings profile loses its name once another session is made

A device's first profile is made named for its class ("Desktop", `RootSettings::ensure_profile`),
and the session picker lists it so, but after a second profile and then a new session it lists it
as "Profile", the fallback `RootSettings::named` gives a block whose metadata has no name: what
the profile block's node holds as metadata changes under it, while the session made the same way
keeps its name (found porting be-root's sessions test,
be-host-tests' `opens_sessions_of_every_type_and_uses_a_profile`).
Done when: what drops the name is found, and that test asserts the first profile keeps its name
after a new session.

## 77. A large blob's payload costs more than its reader's one copy

What is left of a 32 MiB file dropped on a canvas (be-host-tests'
`a_large_file_dropped_on_a_canvas_streams_in_steps_no_longer_than_a_small_ones`):
- The image editor holds the payload twice: the bytes `LiveContent::read_range` read, and the
  copy `ContentProjection::payload` makes of them (`Payload(bytes.into())`), beside what it
  decodes. A `Payload` that keeps the read's buffer, or a decoder fed a piece at a time, holds
  one.
- `read_range` grows its buffer by doubling, since a range may run to the end (`u64::MAX`); a
  reader that knows the length (the payload's) could reserve it.
- A replica's read of a part it reuses passes the bytes through the type module
  (`Effect::ReadPart`, and `RangeRead::fill` clones each piece): bounded by a piece now, but the
  stack could answer an editor's range of a stored part itself, never handing it to the module.
- A step of the stack's reads or seals at most a chunk, which be-block-store's `ChunkerConfig`
  caps at 4 MiB: data with few boundaries (zeros) always reaches it, about 450 ms a step in a
  debug build. A smaller maximum, or sealing a chunk across steps, would shorten it.
Done when: each is done or set aside in decisions/, and the test's memory bound is tightened to
match.

## 79. A test's `settle` returns before a wake that lands after its last frame

beui-platform-headless' `Gui::settle` (`testing/gui.rs`) returns after a frame that changed
nothing, even when the app woke after that frame: an async answer that arrives a moment later
(an image's payload read, be-sdk-beui's payload memo) is not drawn, and tests that wait for one
use `settle_until` instead (be-sdk-beui's `an_image_whose_payload_arrives_late_shows_it`). In the
real host a wake asks for a frame. Done when: `settle` runs until no frame is asked for and no wake
is pending, and the tests that worked around it use `settle`.

## 80. A picked file is read whole into host memory

A file a person picks for an app (`host.pick-file`) streams into its editor's block a chunk a
step, as a dropped one does, but the platform's picker reads all of it into memory first
(beui's `PickedFile` holds bytes), where a native drop hands over its path. Done when: a native
pick hands the host a path it reads a chunk at a time, as a drop does, and the web's pick and
drop keep the browser's `File` rather than its bytes.

## 81. A second whole-text rewrite by another client never lands

In be-host-runtime's naming test, a `TextBlock::rewrite` of a text another client had already
rewritten stayed owed ("edits owed: 1") until the test timed out after 60 s, where an insert at 0
landed at once (found removing web views, which made the test use a text block). It may be
rewrite's replace over a text already rewritten, or the stack reading a stale `content()`. Done
when: the cause is found, and a be-host-stack test rewrites one text from two clients in turn.

## 82. A file dropped on a canvas always becomes an image block

The infinite canvas makes an image block of every file dropped on it, whatever its type, so a
dropped WAV becomes an image block no app can show (found adding sound under the root). Done
when: a drop makes a block of the type that takes the file (an Audio block for a WAV), and a
canvas test drops a non-image file.
