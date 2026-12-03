# Collected reviewed work (rebase-merge)

The description of [blockeditor-org/be3#1015](https://github.com/blockeditor-org/be3/pull/1015), kept here so it can be edited like any other file. Delete this file when the pull request merges.

One branch that collects reviewed work, so it lands together instead of as many small pull requests that conflict while CI waits. The commit list shows what is included. Each piece is one or a few commits on a linear history; merge with **rebase** to keep it.

Nothing is added until it has passed review and `./scripts/verify` has passed on the exact commit the branch moves to. The branch is treated like main: rebased onto main when main moves, and force-pushed only for that.

## Open work (resumed 2026-11-24)

Development resumed on 2026-11-24, with eight builders. Nothing below is on this branch yet. Branches are on origin.

**Being built:**
- Hosted blocks: 4e-2 rebased with its review fixes, then acceptance-2 rebased, then the backlog's "keep hosting through a closed editor, under verify load" flake.
- Restart carry (b): `journaled-edits-restart-carries` rebased, with its must-fix.
- `flush-after-revoke`, then the counter-seal flake.
- `editor-asks-outlive-reopen` (an editor's in-flight put, append or log read answered once across a reopen), fixing review points; then an editor's range read across a reopen.
- `flakes-server-runtime` rebased for review, then plans/one_way_in_the_block_stack.md.
- Host adapter 4g7a2, then 4g7b and on.
- The member list leak through the organization's log, then the owner transfer's accept step.

Landed on 2026-11-24:
- `chat-stall-3`: an editor's log read in flight when its replica reopens is answered; before, a fresh chat editor could wait forever.
- `block-rows-columns-2`: every column that names a block is listed with how forget_blocks treats it, and forget_blocks refuses a block a link still grants.
- `flakes-batch-2`: two flakes fixed at the source (be-server's WAL switch under load waits for the other connection, and a contained panic outside be-host prints one line instead of a 300 MB backtrace); `Streamed` folded into `Blob` with `read_span`; `be_block_type_host::Host` gets no-op defaults.
- `journaled-edits-restart-carries-4`: a restart carries what was numbered after its seal, on every replica, and journal replay carries a restart whatever seal the journal starts from.
- `editor-range-reads-outlive-reopen-3`: an editor's log read, part put, append and range read are each answered once across a replica reopen, an append never lands twice, and a release carries no editor calls.
- `owner-accepts-3`: an owner transfer is an offer the new owner accepts: offer, withdraw and accept are in the log; an acceptance needs the acceptor's current keys and View; a revoke, a ban or a revoked link ends the offer.
- `host-adapter-4g7a2-3`: be-root is worded and laid out as be-host, fills its window and uses be-host's menu; agent credentials are the host's bundles and the organization is optional (step 4g7a2).
- `one-way-in-apps-1b`: the frame registers a pan-and-zoom editor's zoom actions and one ZoomBar shows them; the logic grid, map and canvas zoom through it (verify: only the known flaky lease test failed, fixed separately).
- `seal-states-go-by-part-6`: a session's state seals by its own part, and an editor's put that a replica carries leaves out its own state parts.
- `windows-restored-chips`: on Windows, windows from last time wait in chips and restore from the start menu; two dead-code errors on Windows fixed.
- `one-way-in-apps-2`: one replace panel (ContentFileReplace) for the image, audio, PDF and game module editors; each file type says its extensions and MIME types, and pickers filter by them; m4a, oga, pnm and tga are recognised.
- `one-way-batch-3`: one way each in the block stack: one export of a subtree to a block file (refusing owner-only blocks and unchecked parents), one read-change-write loop (Peer::update), and the type-module WIT maps onto the block stack's own types with one wire form for hashes (verify: only the known flaky lease test failed).
- `one-way-in-apps-3`: step 5, a name too long is refused and the editor says why (`Editor::notify`); names taken from content are cut with `metadata::clip_name`; file types list their media types.
- `tools-batch`: one-way-in-the-tools steps 3-8 (browser rasterizer, build helper by content hash, Painting::render takes the original file, Storage::put_content_addressed) and be-tool-local stress. A manifest without an `executable` field, now required in `ManifestFile`, fails to parse, so its build is downloaded again. Untested: a real Chromium rasterization and Bunny storage HEAD.
- `invitations-no-pending-4`: an invitation is made whenever the organization shares outside (not gated by link sharing) and has no pending grant: its first opener becomes a contact with the access chosen, and a failed contact link leaves no share link. `links.grant_block` is gone.
- `host-adapter-4g7b1`: a root's embedded editors are served through its host (forwarded instances, relayed ops).
- `flush-after-revoke-6b`: a flush keeps its mark until a seal settles it, and seals what it answered ahead of once the block owes a seal it can make; fixes the lease flake. Backlog §32: a Host event held during a join can override its answer.
- `one-way-in-apps-4`: worker messages are typed, and a shared worker's jobs carry tickets so each answer goes to the job it answers (extras dropped).
- `kept-content-1-3b`: a kept subtree reads its showing Kept's context; overlays and context menus build their body on each open and drop it once gone; Scroll settles a fling or release on its nearest snap stop; an HTML overlay dropped while shown gives the focus back.
- `counter-seal-flake-2`: every installed host waker is woken; a replica that gains the lease takes a head it heard of while not the holder. (Verify: keep_hosting_outlives_the_editor_until_stop fails on mega too; a_block_just_made_in_a_folder_lists_the_folder_among_its_backrefs flakes ~9% under load on mega too.)
- `one-way-in-apps-5`: one block-tree walk for the files pane and the block picker (block_tree); a folder's rows get the files pane's row menu (block_menu; can_move_out_of takes a block-type lookup); plans/one_way_in_apps.md done.
- `host-adapter-4g7b2`: be-host runs its core under --root and serves the root's editors through Forwarded; be-root shows the session's editor full-window and the signed-in block stack; a root's paintings carry its apps' screens; an agent made for a root that stopped waiting is removed; root views compile only where --root does.
- `backrefs-flake`: the backrefs test waits for the server to make the folder and child before it edits the folder (test timing; 18/200 → 0/800).
- `host-adapter-4g7b2-tests`: tests for agent undo, a deferred agent and the stop after a protocol break; fixes a deferred agent taking the credentials of the one made before it.
- `dock-defaults`: docks derive ids (stepping past held keys), a `stage` short form, chrome panes, standard panels and side panel sizes; editors moved to the short form.
- `host-adapter-4g7b3a`: be-root shows the block children its session's editor places, opens the editor each placement names, settles them by key, and takes presses only where a child shows.
- `fonts-on-skrifa`: fonts on skrifa, harfrust and zeno in place of FreeType and HarfBuzz; shape plans, coverage and metrics cached; system scan reads only headers and cmap.
- `missing-object-not-unreadable`: a head whose objects are missing is not-yet, not unreadable; not-yet loads wait on the join, are bounded, and run no jobs on default content; host reads of a not-yet block fail at once.
- `hosted-blocks-acceptance`: hosted blocks step 4e (be BLOCK host), players carry on with the next host, a closing replica does not rejoin, kept hosts say whether they host now; export checks not-yet beside its content (wasi ICE).
- `kept-content-4e`: a sheet is one Scroll with sticky items, a bar range and snap stops; its grip lowers it at once keeping the content scrolled; a pull past its end fills with its surface; a scroll never anchors on a sticky item; pagers wheel and key back between stops.
- `hosted-blocks-followups-2`: the hosted blocks review suggestions; the host menu says whether a kept block is hosted here now; drive prints descriptions and bare text never matches them; export checks not-yet before asking the server.
- `motion-springs-4`: back slides and toasts move on springs that carry the gesture's speed; toasts swipe to dismiss and one let go after it expired while held still leaves; a toast its owner removes slides off; Movement::Enter/Leave removed.
- `no-held-keys` + `host-adapter-4g7b3b-4`: the gift system and held keys are gone; an editor asks for the keyboard to move into a child with a growing count in its layout commit, and the host acts at the commit (the child takes it if up, else the placer blurs; an ask that cannot apply ends); be-root moves the keyboard into asked children, tells placers child-focused, and takes active ones back (4g7b3b).
- `host-adapter-4g7b3c`: under a root, a child that shows takes its placer's frame (taken back from every child of the view by a press outside or Escape), and docks join across apps through one `Docks` and `host.dock`; be-host waits for blocks a root asks for before they are listed.
- `export-through-artifacts-7`: export goes through artifacts: an export is a block that follows its source, made again by the source's exporter, with its settings and fingerprint under separate keys, standing failures reported, and no parallel export APIs; `transfer::Open::content` returns a boxed future to avoid a rustc ICE on the web.
- `flakes-6`: a root counts as settled only once no app is starting or compiling and it has stepped with every answer it was given, and a held rejoin takes only its own next entry (same origin, base and sequence), replaying only entries past what it heard.
- `flakes-7`: only the present of a frame that was asked for meets a need, so a `frame-needed` heard before a present the app made unasked is still drawn (the stale "editor is opening" under be-root); the not-yet export test waits out the references read before holding answers.
- `flakes-8`: a `next` the sandbox answers inside a root's call counts as an answer the root has yet to step with, so the root does not settle with frames still to take.
- `host-adapter-4g7b3d`: under a root, previews (shown in their child's place, `ChildPreview::Composited`), blocks opened from root editors, the host's block catalog (`host.block-types`), and a placed pan-and-zoom child's view (`host.place-content`); an app asked for no screens is asked for no frames.
- `host-adapter-4g7b3e`: under a root, a child placed turned, faded, at its zoom, fitted and under occluders, and one app per staged app and one editor per block shared across places (other places draw copies).
- `host-adapter-4g7b3f`: under a root, editors' drags carried by the input router (`drag-block`, `drag-accepted`, Escape puts a carry down), and their menus, details, child-menu picks and leave-frame routed as be-host does.
- `host-adapter-4g7b3g` (dialogs): under a root, pickers, rename forms and Export dialogs as dialog children (`shown` = block or dialog, `host.tell-shell`); creations, artifact settings, host panels and web views are left in the plan.
- `host-adapter-4g7c`: the root shows the views its apps anchor (menus, pickers) outside their groups, stacked by open order; presses dismiss them as in be-host; keys go to a child an anchored view places and back to its owner on close.
- `flakes-9`: undo steps timed by when an edit was relayed; a stopping stack closes its connection at once and account reads retry on a new one; an offline edit merges with no base when the ancestor is held nowhere; a preview canvas gets no view until its stage is measured (no stray glyph, no pause).
- `keys-asserts-webviews`: input for an unannounced screen is dropped (no queue); a view that gets the keyboard is told the held modifiers as state with its focus; duplicate dock ids assert; web view leftovers (GTK/WebKit fixups, bootstrap packages) removed; an export stores the theme shown when its dialog opened.
- `host-adapter-4g7b3h`: under the root a dialog on a phone opens as a sheet, Escape keeps the keyboard in an active child, and a web view fails with its message as under be-host.
- `follower-fetches-heads`: a replica following its holder fetches the holder's seals (one at a time per block, skipping its own, cancelled at stop); a canvas with no measured camera takes no input.
- `sheets-motion-toasts`: springs overshoot once and land (SpringMotion); a sheet thrown or let go settles on its stop with the release speed; content flung past the top moves the sheet; the back gesture slides a dialog away; toasts shrink to fit a narrow screen.
- `flake-not-numbered`: an entry of the order that waits for its key counts as heard only once it opens, so it is not passed over when the key arrives (one cause of "1 submitted, not yet numbered").
- `join-left-suspicions`: of a block's joins on their way only the newest still out answers for the session, and a dropped join stops holding events once no other is out.
- `host-adapter-4g7b3i..k`: under the root each place gets a live editor of its own; a child taking the frame stays in place as its panel opens and closes; a creation child makes its block as under be-host, and a failed creation tries again once committed again.
- `checklist-on-canvas`: a new canvas card takes the size its child tells in the undo step that added it (one step per add, paste or drop, any resize mode); closing an editor commits its open undo groups; be-host reports no size until its app tells one or presents a frame.
- `host-adapter-4g7b3l..o`: under the root, an artifact's settings open in a dialog whose list escapes it; every host panel opens through host.show-panel and the root's statistics overlay is gone, with one statistics feed for all Performance panels; dialogs in an edge-anchored view open as sheets; a web browser tab says why it shows no page.
- `host-adapter-4g7d1..2`: under the root, be-root draws the one command palette (Ctrl+Shift+P or a frame menu's Command palette) with the focused editor's actions and those of each editor around it, gated as be-host gates it and shut while locked or in a dialog; F6 and Shift+F6 move the keyboard between the apps' views in be-host's order.
- `host-adapter-4g7d fix-ups`: F6 under the root stays within an app's modal dialog or menu and leaves a picker, as under be-host; the Performance panel painting no longer catches live statistics.
- `host-adapter-4g7e1`: under the root `--desktop` shows the desktop shell as the session's editor, its OS services left for 4g7g; the root tells its apps the host's wall clock and UTC offset.
- `host-adapter-4g7f`, `host-adapter-4g7e2a`: drive reads the root's accessibility tree under --root (own surfaces described only while asked, changes only); a root frame ending with its apps unstepped wakes its host; a desktop session docked under the root joins the desktop's dock. open/close/raise of app windows deferred to 4g7e3.
- `host-adapter-4g7e2a` follow-up: the docks learn every docked child before any is asked for its screens; the 4g7e3 plan split into e3a..d.
- `kept-content-5`, `kept-content-6`: one `Card` under popovers and dialogs (`PopoverPanel` and `DialogCard` gone); the colour wheel stays on the gpu (decision recorded).
- `headless-retire`: plans/headless_apps.md, fully built, deleted; its references point at guides/apps/runtime.md "Headless", and the real-deploy run is in plans/backlog.md §22.
- `kept-content-7`, `kept-content-retire`: one find_text and shared dock fixtures; plans/kept_content_and_one_scroller.md retired
- `headless-noise`: a headless runtime reads only the modules of apps with a host component
- `signed-logs-6`, `signed-logs-7`: content edits announce nothing, only log entries do; apps' sign/verify services removed; decision recorded, plans/signed_logs.md and plans/chat.md retired
- `hosted-blocks-5`: the share dialog was already built; step removed from the plan
- `host-adapter-4g7e3a`: the desktop host runs under be-root and its windows reach the desktop; be-root wakes its host when an app wants a frame after the root's frame was done
- `pure-guests-1`, `pure-guests-2`: pure guests' few WASI calls are answered natively and on the web, held to RFC 7539's vectors; the pure guests build in the guests' wasip1 plan (opt-level 3, pending the user)
- `pure-guests-3`: a module from bytes' spawner chooses its seed; the plan is built and deleted
- `one-way-host-1`, `-2`, `-5`, `-6`: one panic container the hook hears for every guest thread; one RootSettings in be-block; the push device state publishes itself; one FailureBudget for restarted guests and programs
- `host-adapter-4g7e3b`: the root shows program windows where its apps place them, from pictures the desktop host hands it; drive's settle waits for a shown program window to draw its configure
- `one-way-host-3`, `-7`: one shared test server fixture in be-host-server; the test harness is ordinary code in be_host_stack::testing (decisions/test_hooks_are_ordinary_code.md); FailureBudget keeps restart counts
- `dialogs-dock-1`..`3b`: a Window points at its anchor and may block its owner; a DockDialog drags within its window; dialogs are sheets on phones
- `hosted-blocks-6`, `-7`: the gem hunt, the first hosted block type, played through its host; a Join editor's frame offers no content actions and its row marks it joinable
- `android-link`: be-host links for Android again (Oboe on the NDK's shared libc++ beside V8's; decisions/one_cpp_runtime_beside_v8_on_android.md); the broad check links be-host's Android library and leaves out wasm test modules
- `demo-top-bar`: beui-demo's top bar fits a phone-wide window (actions as icons, theme under More); the styled ActionBar takes `labels` as a Prop.
- `beui-vello-1b`: wgpu 30, the renderer benchmark in the suite, and overlays that keep wasm-bindgen 0.2.130 binding the browser's WASI modules.
- `authorship-1`: steps 1–3 of the authorship plan: signed log heads compared across devices through sessions, relays and commits; forks and misbehaviour kept as verdicts.
- `dialogs-dock-5`: dialog plan steps 4c–5b: dialogs as hosted windows anchored in the dock, hidden under the lock, with the review fixes.
- `clippy-mechanical`: clippy's mechanical fixes across the workspace's crates.
- `host-adapter-4g7e3c`: the root hands program windows their input; a composited window let go of loses the keyboard; router scales deltas to a zoomed surface.
- `beui-vello-3`: Vello (vello_gpu, vello_common) linked into the beui app library (+1.2% library size).
- `authorship-1d`: one person's devices compare log heads through the account's block (bounded at 512, forward only on agreement); log-head signatures bind the organization.
- `clippy-design`: the clippy lints that need a decision per site, fixed or allowed with a reason at each one.
- `drag-dock-tabs`: declarative_dragging step 3 landed; the plan keeps only the cross-app step.
- `authorship-4`: a block's log doubt showed as a bar above it with Details and Dismiss; that bar was removed later (see `remove-fork-doubt`). The authorship plan's open items are set aside in plans/deferred/authorship.md.
- `keys-backlog`: keys a contact sealed to a replaced key open with retired secrets; an acceptance over the account's bound says why; offers of ownership are listed under "Offered to you" in the files pane.
- `dialogs-dock-6`: a window of its own points at its anchor, blocks its owner across windows (a no-owner cover blocks only its own window), closes while locked, and pushes the lock state.
- `fix-type-module-restart-count`: a restarted type module's replica takes no edit before its rejoin opens it, and gets each edit once, offline or through a second restart.
- `dialogs-dock-9`: a dock dialog is a window of its own where windows are hosted (fitted to its face, no beak, moved by the host, focus kept and given back), and a confirmation stays open on a press in a sibling frame.
- `keys-followups`: a contact's resealed key stays the contact's, so sender_may runs on every open; a new phrase is shown every key sealed to the account; reseal through intermediate keys and after relink; the offers, mutes and notices reads count under one lock.
- `member-names`: removing a member, or forgetting an agent, changes and announces every block they could view.
- `beui-vello-5b`: Vello steps 4-5 (the renderer and rasterizer draw with Vello, a lost device stops the renderer, the filter blurs with Vello) and a surface's view format as an option, so raw apps' surface configuration stays flat.
- `log-head-flake`: the growing-log comparison test waits for the server's answer at the relay (Relay::held) before the log grows.
- `pure-guest-opt-s`: a pure guest's own crate builds at opt-level s in a release build (about 5.6% smaller apps).
- `backlog-30-31`: the shared WIT's hash and uuid, and be3:ui's block-ref, are list<u8> as on the wire; a move into a block's own descendant is refused on the device; a secret shown once survives a stray press on its scrim.
- `beui-vello-7`: paintings hold paths (Content::Path), the tessellator and lyon go, one merge rule for seamed fills in raster and renderer; plans/beui_on_vello.md is done and deleted (decisions/beui_draws_with_vello.md).
- `server-protocol-26`: §26 of the server protocol plan, split; a replica's logged input that arrives while it loads is queued as a job.
- `flakes-15`: an_editor_hears_the_author_go waits for the restarted stack to connect; five §15 flakes no longer reproduce.
- `host-stack-shared`: be-host-stack tests start from no notices or account reads.
- `host-adapter-4g7e3d`: program windows' statuses and closes reach their placer under the root; be-host answers close with windows open.
- `gpu-webgpu`: surface-configuration takes view-formats as a list again; decisions/be3_gpu_matches_webgpu.md and decisions/be3_gpu_is_wasi_webgpu.md, and plans/be3_gpu_is_wasi_webgpu.md (wasi:webgpu 0.3.0-rc.2, pinned and fetched).
- `host-adapter-4g7e3d-sugg`: 4g7e3d review suggestions: a close answered once the session ended, only the shell's windows worded; under the root the core's repaints stay the root's to ask.
- `dialogs-10`: a Dialog opens as a window of its own where windows are hosted, at its level (session notices Raised, above the programs' windows); the desk harness lifts no scrim.
- `dialogs-clear-color`: a dialog's window of its own clears to nothing, not its app's surface; the export dialog's child sits inside the card's border, rounded by the card's inner radius (card tokens RADIUS, BORDER, INSIDE_BORDER, INNER_RADIUS).
- `backlog-7`: backlog §7 sessions: a reader outside the session replays a journal by parts; a stateless request's scope reads only its own block's parts (Scope::check); hosted channel slow-down (configurable burst), waiting join, newest handshake, inherited players; a recheck drops only the admission it checked; an edit given again by its part goes as its kept submission.
- `backlog-8`: a list's code lines keep their continuation spaces in their marker, so code lines up with its fence; notes on macOS live resize and a view given the keyboard early.
- `host-adapter-4g7g1`: be-host serves the screen lock and displays' keep changes under --root; under the root the host's frame is begun for its clock but not ended; survey of the host tests 4g7g2 must pass.
- `host-adapter-4g7e2`: the root floats the windows its desktop shell opens, moves and resizes them as their apps ask (touch and pen included), keeps them within their opener's work area and clear of the bar; root tests for a joined canvas's tab menu and a joined block's details.
- `host-adapter-4g7b3f-4g7d1`: files dropped from outside reach the view under the pointer under the root, and quick open runs under the root, the host finding blocks and opening the one chosen.
- `host-adapter-4g7g2b`: host tests for the root's own members, invite, agents, contacts and share-link UI, using be-host's test ids and layout.
- `host-adapter-4g7g2a`: the root's accounts, host menu panel (sized to its rows, closed by a pick, a sheet on a phone), Running Apps and session picker on a stopped session app, as be-host's own UI.
- `backlog-9`: a stopped sandbox keeps saying why, the PDF renderer keeps its documents, children as an array, game layout indexes, a lift wakes only its own readers, a first measurement at once.
- `one-way-in-the-host`: one grip rule in be-lib-geometry for the window stack, be-host and the dock; the host's windows and program editors are pushed, not polled; why the two shrink rules stay apart.
- `gpu-wasi-webgpu-3a`: local interfaces take async funcs and streams; be-wasm-gpu-host answers wasi:webgpu; devices keep to their own objects and limits; apps draw through wasi:webgpu; shared textures stay read-only.
- `host-adapter-4g7d1-rest`: the root's palette lists the host's own rows and names editors' rows after their blocks; Switch account waits for a session chosen.
- `backlog-10`: a part read for a replica counts as unsettled until it is answered; flake counts recorded in the backlog.
- `backlog-11`: a large blob's header loads only its first part's path; a failed drain drains again on keys changing or a lane command ending; unread badges on picker rows and tabs; a re-export carries imported history; a block known only through a reference is told when it changes, and its follow goes silently once it may not be known.
- `gpu-wasi-webgpu-3b`: be3:gpu/device goes, wasi:webgpu is the only app gpu; createView on a destroyed texture is valid as in JS WebGPU; the gpu host's maps use foldhash.
- `gpu-wasi-webgpu-4`: a canvas is shown as its alpha mode, colour space and tone mapping ask; an unset alpha mode shows opaque.
- `gpu-wasi-webgpu-5`: a per-draw gpu call records into its pass in place, ~50 ns instead of ~125; the lost-device check takes no lock.
- `gpu-wasi-webgpu-5b`: review follow-ups: getConfiguration returns what was configured, looks are batched in one submit, and a pass that cannot begin raises once at its encoder's finish.
- `backlog-10-2`: a host panel tab takes the keyboard under the root; an image read by range after its header grew reads its whole payload.
- `backlog-12-3`: walks tell thinned history from a root; search waits for the device at rest, follows the indexes it may compact, keeps its answer while it runs again and leaves out blocks shared alone; a block made here is placed by its parents.
- `backlog-26`: access logs are checked once across restarts, joins and the server's reads, and authority from another log once as of each head. Behaviour change: a key escrowed under a log not yet checked answers Withheld where it answered nothing.
- `backlog-10-3`: be-host focuses a host panel its placer asks the keyboard for, as the root does.
- `host-adapter-4g7g2-palette`: under the root, apps draw in the host's preferences, the session's editor takes the keys it intercepts over its children, and be-host's palette host tests run under the root.
- `backlog-13-3`: organization policies select their own values; Android push notifications carry their own icon; a new phrase keeps a contact's row and reseals in one transaction; a local account offers no Share, Shared with me, contacts or share links, and the web asks to keep its storage; drive's present-late steps a frame between layout and present.
- `gpu-wasi-webgpu-6`: async pipelines are made natively off the app's thread, on at most two contained worker threads per gpu, with error, out-of-memory and internal scopes; a waiting poll blocks on whichever pipeline is made next.
- `backlog-12-store-s10-3`: a commit refused as stamped too far ahead is stamped again by the server's clock and sent; the refs keep what replaced what, a seal on a replaced commit is made again holding the replacement's objects, and an exhausted rewrite is retried on the next drain.
- `gpu-wasi-webgpu-7`: the guest names dropped tickets to the host in `[poll]`, which lets them go; maps and work-done still run, their answers forgotten.
- `host-adapter-4g7g2c`: a linked root runs on the web page with its own gpu device, its apps draw into canvases their workers are handed, the root wakes its page between frames, and be-host's root serving moves into root::serving.
- `backlog-32`: `./scripts/test` runs a crate's named test targets as built; Linux windows are named by the installed applications' entries as a signal, with one way to list Linux programs; a Host change held during a join and older than its answer is dropped.
- `backlog-12-listing`: a cached listing keeps a row per block, so a change writes only what joined or left, and the server pages a folder's children by range; `download-urls` takes a holder, and a replay fetches only its own block's parts.
- `backlog-25`: edits under a held tentative layer land beneath it; one projection per block per instance, and a block asked for as another type reads as failed; a detaching editor commits its undo groups; a voided drag holds nothing.
- `backlog-26`: a kept access log writes only the places an append adds, in order and failing closed; authority rests only on paths that hide no lowering and, for a block's log, no retirement (an organization path's is an accepted limit).
- `host-adapter-4g7g2c4a`: be-host's page runs a root in place of its own UI, its apps saying when they started and starting their hello's while from the frame after, with a bound on loads; web host tests can run their scripts under the root.
- `backlog-22-24`: apps' audio players move into be-host-audio, so `be` links no ALSA and answers a play with an error; buck2's lost-blob exit is recorded as 3, which retrying never retries.
- `host-adapter-4g7g2c4b`: on the page, a host frame where the root is still drawing keeps the root's last accessibility tree; an app's module load is bounded at five minutes, for loads that never finish; the failing root counterparts (a picker's Canvas under the root makes no block, contacts on an unfocused page, grown) are recorded in the plan.
- `root-picker-creation`: under the root, be-host does every block command the root's editors send (placing a picker's block, moving, deleting, undoing), not only leaving, so a canvas made from "New in My files…" lands there.
- `backlog-21`: `view!` calls one children setter per shape, which asks the slot type for that shape's trait directly, so a children slot's error notes no longer name `ChildShape` or `TakesChildren`; compile-fail cases can pin those notes with `//~ NOTE`.
- `backlog-17`: both cores drag a press only once it moves 4px (8px for touch), carried drags keep their window, a kept embed moved by a timer is told only where the frame leaves it. Behaviour change: a small vertical wobble on a number input or toast now starts a drag.
- `backlog-20`: a view given the keyboard before its app has a window for it focuses once it has one, and a catcher taken down with the keyboard tells its app the view lost it.
- `root-picker-creation-2`: the root names each app's pane after its app; what the host forwards an app the root spawned waits behind the frames that open its editors; the popover and chat web tests run under the root.
- `backlog-24`: `./scripts/buck` restarts buck2's daemon and tries again when re-relay forgot a lost blob during a failed run.
- `streamed-merges`: a compaction writes its merged search segments through a part sink, a window and a term at a time, so the idle pass merges tiers of any size; now collected when let go of (guides/blocks/client.md, "Unnamed parts").
- `backlog-24-rasterizer`: the browser rasterizer drops Mesa, LLVM and all but the en-US locale (683 MB to 408 MB, previews pixel-identical) and carries the libudev it borrowed from the host; sysroot sets take `-PACKAGE`.
- `backlog-26-3`: a retiring key's administrator bit is proved from each organization log served whole from its root, which a server can neither reduce nor withhold, so an ex-member takes a new phrase too; retired keys bar only records naming a head at or after the retirement.
- `backlog-34`: the drag threshold's leftovers: the pen tool asks for every sample before its stroke begins, a carry lifted with a dock window open counts only the places it can drop in, the HTML core's drag starts in no window until it moves, and `drive hold` refuses an app that is not running.
- `backlog-2`: `drive step on` makes a recording of opening a document the same every run, a stopped clock's frame waits for no command held for the server, and a dock bar keeps a deeper pane and slot across a save.
- `backlog-34-2`: the drag threshold review's follow-ups: `Board::placed_in` shared by `place` and `rests_of`, the canvas pencil asks for every pen sample before its stroke begins, `be_host_runtime::app_ids` for `holdable`, and `drive hold` documented as refusing an app before it starts.
- `backlog-7-3`: terminal hosts claim the lease from a viewer in turn by client, counting only hosts that may edit and waiting on a stuck host before them for `UNHEARD_HOLDER` at most; a replica's opening carries its device's presence (`opening.shown`), so presence survives reopening and a terminal host shows itself from its first presence; one `below_floor` predicate for passed-over entries; a kept submission carried over a restart goes again under its id.
- `backlog-15-snapshot`: a restarted app's editor is always sent its snapshot (shown by a be-host-runtime test); the root closes a let-go instance's editors (`Forwarded::close_all`), which had kept their blocks open for good.
- `backlog-24-cdp`: the browser rasterizer drives chrome-headless-shell over the DevTools protocol pipe itself; Node and Playwright leave the previews (release 424 MB to 281 MB, 54 s to 15 s).
- `streamed-part-writes`: a type module streams a part through a host part-writer (guides/blocks/client.md, "Unnamed parts"); writers are refused under a stateless request, bounded to 8 MiB unsealed, and let go of when dropped or their module restarts; Peer::put_part is gone.
- `backlog-15-closeall`: the host's served editors are a `Served` list that closes their instances however one is let go; exiting and a stopped root shell close every instance.
- `backlog-24-cdp-2`: the browser rasterizer's review suggestions: F_DUPFD_CLOEXEC, Chromium makes its own profile dir, load waits on an evaluate, unanswered requests and a closed pipe's exit status are reported.
- `canvas-bars-race-3`: a joined dock saves nothing until the root has taken its restores; restores withdrawn, released or reaching no root are answered at once; a descendant's waiting restore holds back only its own owner's requests.
- `effect-wake-order`: a docked child's declaration and requests go in one effect, since effects woken by one change run in no set order (now said in reactive.md); an unchanged declaration is not declared again.
- `demo-carry-keys`: the demo's bin and list drag samples carry their own key types, so carrying one no longer lifts the other's row.
- `root-picker-creation-4`: the share-dialog test waits for the dialog's access data before pressing (a race, not a regression); an app sends frame_needed itself once it lays out anew, and Surfaces drops paintings at a size the new layout no longer has; `redescribed` removed; be-host logs a dialog dropped for want of a shell.
- `backlog-26-4`: a device signs whether it may administer when it takes a new phrase, proven from the organization log's path; a path keeps whole every retirement that may retire an administrator (organization logs only), so a server cannot hide one; a block's retirements stay off other readers' paths.
- `carried-behind-in-flight`: an edit waiting behind one in flight over a restart is carried and lands once, without a snapshot to a live editor; keep-carried takes its restarts
- `review-nits-rp4-b26`: review suggestions for root-picker-creation-4 and backlog-26-5 (be-sdk fit-view frame ask, organization-log path tests, keys guide)
- `lowered-agent-key`: a bound agent lowered to View keeps reading its block: a rotation seals new epochs to whom key work lists right away, an editor re-asks keys before rotating, and a bound agent follows topic.keys only for its block and those below
- `backlog-17-face`: a carried item floats as itself through a replica that draws its node at the node's scale (one replica per node; SSR and wasm copies alike), drawn whole where it floats and put down only at home
- `unnamed-parts`: a part's chunks are kept by name across collections (open writers, outbox entries, older commits, unsealed edits), and a part written in pieces seals as a whole write does.
- `restart-limit-tests`: host tests can lower a block's replica restart limit at open (tests only), so the slowest restart test drops from 28 s to 0.3 s of CPU.
- `backlog-17-refit`: the display settings' camera fits the displays, and from a carried display's lift on, every place it can go; a carried source is measured at each point and held where it was grabbed (`Carry::lifted_from`), and keyboard carries retrack when it is laid out again; canvases that own their camera read their view in their own points.
- `owner-lowering-rereads`: an owner lowering writes and persists its unsure mark ahead of the send, generations tell a stale reread from a fresh one, withheld drains are capped, and a failed read rereads rather than guessing.
- `peers-preview-held-edits`: peers see a held edit as a tentative layer (by client, then layer number) before it is released; an absorbed operation drops an earlier set only when nothing else reads the field; layers leave once the order passes their commit, and oversized layers (count or bytes) are not shown.
- `unnamed-parts-ledger`: a collection passes over parts claimed or pinned while it walked; the ledger keeps an object's first note; presence walks count as one access; a store with no identity is never collected.
- `owner-lowering-unkept`: unsure marks and their refs rows change under one lock; a log whose awaited row the refs refused stays unsure until it is kept; an edit whose log stays withheld is set aside as Withheld, to restore later.
- `ci-old-prs`: CI no longer installs Python Playwright for checkouts from before the Node rasterizer; AGENTS.md says workflows serve the current tree only and may break old pull requests' CI.
- `backlog-34-canvas-view`: one meaning for a canvas's view: be-sdk hands an editor its camera in its named canvas's own points (`name_canvas`, followed in the same layout), every `Canvas` reads its view locally on both cores, and `local_view` is gone.
- `backlog-7-join-seal`: a made-up session's seal of edits the server already numbered is no longer marked offline (`server_numbered`), so a crash, rejoin and drain no longer land an edit twice; `pause_rejoin` test hook.
- `flakes-batch-6`: none of the six section 15 flakes reproduce (three already fixed); a stalled stack wait now prints each open block's replica head, lease and server head; backlog notes what CI kept.
- `small-followups-1`: canvas-view review follow-ups (`name_canvas` dedupe, window check, same-frame `canvas_rect()`, the game overlay in canvas points, a same-frame move test), join-seal review follow-ups, and a best-effort macOS live-resize fix (`kCAGravityTopLeft`, untested on a Mac).
- `host-adapter-root-surfaces-3`: the root's app canvases on the web follow its layer list (canvases-2), the root keeps a view's last frame until its app paints it again (kept in `painted`), and be-root draws the workspace backdrop; web counterparts for tab switches, shown-again and grown pages.
- `host-adapter-4g7g2d-root-default`: be-host runs be-root by default natively (`--root=APP`, temporary `--own-ui`); host tests run under the root, with the 45 still on its own UI listed in the plan's 4g7g2d; panes named by `is_bar`, Running Apps pushed, a child's stop shows a toast, the menu button hides, taps intercepted.
- `fix-scroll-regression`: every faded scroller drew blank once scrolled and showed no fade at rest, since the Vello move: a glyph's paint transform leaked into the fade's ramps; beui-vello resets it (raster and GPU tests).
- `flake-switch-edit`: an_edit_typed_here_and_not_yet_sent_when_a_switch_writes_its_block_is_not_doubled (18/1600): a drain's merge of a diverged block now moves the open replica to it (`moved_here`).
- `fix-menu-pointer-and-hover-delay`: a child in an anchored view (menus, popovers) inherits none of its placers' occluders, so the pointer no longer reaches a splitter under the add menu; an app asks no frame of its own for input, so a hover leaves no empty frame after it (hover lag).
- `windows-desktop-fixes` (1): be-host-win32-capture builds with wgpu 30 again (`create_texture_from_hal` takes `TextureUses::UNINITIALIZED`); checked with a Windows-target build, not run on Windows.
- `host-adapter-5` (5a, 5c, 5d1): `be3:capabilities` a sandbox instance is granted (net socket/request, files, clock) natively; be-block-client runs over them in a guest; be-host-base builds for a guest; plugins are trusted for now (decisions/plugins_are_trusted_for_now.md: no guest-input filtering); a dropped guest's thread now ends.
- `remove-fork-doubt`: the doubt bar and Dismiss are gone; a log verdict only the server could cause (its own head, this account's heads, Misbehaved) holds the block's log (writes kept unsent, reads as offline, no redactions), while a member's made-up head holds nothing (decisions/a_forked_log_is_held_not_shown.md); regenerating an artifact counts as busy.
- `resend-lost-lowering`: a lowering (revocation, rotation) whose write went unanswered is sent again once a read shows it missing, also on outside authority; a settled one is told to every log it lowered; each log awaits every lowering appended to it (a set per log, kept in the refs) and withholds a log served without all of them.
- `fix-drag-feedback-layering`: one stacking rule for every host: a child lies under its placer, in the hole it punched, so what the placer draws after (a dragged tab's ghost, a carried tool bar) covers it; only a child that takes the frame or is placed Above goes over. be-host's own UI used to lift every live child over its placer (decisions/a_child_lies_under_its_placer_unless_it_takes_its_frame_or_is_placed_above.md).
- `windows-desktop-fixes` (2, 3): on Windows, `--desktop` reads and hooks nothing until the person picks windows or displays in the desktop app's in-app picker (works in VR); a launched program's windows are picked as they open (a launch is let go once its process exits or its pid is reused, failing closed without a start time); a picked window's dialogs on its other threads show with it; placeholders on a picking host say the program is not shown and offer to pick its window. Picks are not remembered across restarts. Not yet run on real Windows.
- `host-adapter-4g7g2c4c`: the web runs be-root by default and idles under it (an idle page draws no frames); a root that rang between frames is asked for another, so drive paints the root on the web; the web scripts settle before each press. Left in the plan's 4g7g2c4b: canvases follow the root's frames, web busy misses an app's step in flight, placed children get no backdrop.
- `controls-not-built-on-button-1`: unstyled Button sets its role and state through typed props (`role`, `expanded`, new `toggled`) rather than a raw accessibility node; `focused` is `focus_request`; dead `on_press` and styled `href` are gone; Pressable folds into Button (plans/controls_not_built_on_button.md step 1).
- `folders-without-an-editor` + `file-tree-modes`: folders have no editor (the folder app is deleted); the file tree lists any block's children as a tree or as small or large icons (TileGrid, the tree's sibling for tiles that wrap into rows), sorted or in order, with a View menu that follows the block zoomed into; a paste travels the focus path to the nearest listener that takes it (`on_paste`/`OnPaste` on any node, Interactive's pastes gone); Tree and TileGrid share `Roving<K>`; a ComponentRef empties with its component; under the root, the files select the block the shell says has the focus.
- `host-adapter-5d2`: a local account's block stack runs in a guest (be-host-stack guest.rs, `seen::scope`); type modules start through a be3:sandbox grant (type-module source, `settled`, granted modules unsettled while they hold work).
- `flake-demotion-discarded`: a type host drops an earlier opening's operation submissions (the reopen replays them) and answers its keep-carried and publish calls as that opening's (epochs in the wit), so an edit heard after its replica rejoined lands once; the unsent list's revision moves on every change it shows.
- `flake-demotion-discarded` follow-up: an earlier opening's publish keeps its error and bookmark to itself.
- `backlog-7-sessions`: a carried edit too large to go inline is kept across a crash (`kept_payload`); a seal made as the connection dropped carries its journal seal, and a drain's merge over it carries it in its place (the server takes a merge's held parent as the journal base, nothing else); relay harness (`with_relayed_test_types`) and a test of kept edits across two crashes.
- `host-adapter-4g7g2e` (canvas group): be-host and the root cancel every pointer a camera takes over; a promoted child is replayed the press or click that promoted it and given the keyboard (be-sdk-root handoff); frame-taking children follow their camera's view (frame-report.laid-view); cards' asks go to the placing camera one move at a time; canvas and camera tests run under the root (the placed view of a frame-taking child and a dock bar's description across a carry are open in the plan).
- `backlog-38-39`: the blank page scrolled far was beui-vello's fade transform leak (already fixed); its raster test now ends the faded run on a glyph so it guards it; be-host lays a child over its placer by the rule that sizes it to the frame (`HostChild::takes_frame` from `Instances::framing`, which needs the content view to have a frame); the carried tool bar test runs under the root.
- `host-adapter-5d3a`: a step that changes what granted interfaces do wakes the spawner; the block stack's instance serves be3:stack (start, stop, the saving long-poll) from crates/be-host-stack-instance, and its type modules run under the tags start hands in.
- `backlog-37-awaited`: a lowering a proof path shows only past its last whole entry stays awaited (`note_log` counts only entries up to the kept head), so a later log without it is withheld; two awaited lowerings survive a restart.
- `host-adapter-5d3c`: a manifest's `"stack": true` names the block stack's instance; be-sdk-root's `Stack` spawns it with its grants (files, timers, net, sandbox) and speaks be3:stack to it; a root can be handed capabilities to grant (`Root::with_capabilities`).
- `backlog-26-lowering-commits`: a lowering (a demotion, revocation or retirement) commits to the logs below it, so a record below naming a head from before it is checked only where the lowering commits to it; a write that lowers its own account reserves the lowering for its asker; held relays are bounded per opening and go with each new epoch.
- `backlog-42-journal-base`: retention keeps the commit a block's journal rests on (and a merge naming it) for as long as the journal names it; a merged seal's base is checked before the write transaction.
- `host-adapter-5d3b-5d4`: the accounts logic moves into be-host-stack's `accounts::Book`, which be-host and the stack's instance both use (the instance keeps its own accounts until 5f); be3:stack's `core`/`ask-core` serve them. Apps compile modules from bytes and spawn them in a protocol of their own (be-wasm-guest-asking shows one the host doesn't know); an app's instances and compiles under way share its bound.
- `flake-relay-owes-a-frame`: a root owes the frame that shows what its host forwarded an app, so a host waiting for its root to settle no longer ends between the relay and the app's own frame request (the checklist-on-canvas flake).
- `controls-composite-item` (Button plan steps 2–3): a roving `CompositeItem` replaces Button inside composites — the tree, tile grid, treemap, calendar, time list and choice ride a `Roving` (options `hand_off`, `controlled`, `focus_disabled`), and menu rows, tiles and the back row are `MenuEntry`s with roles from their checked state; disabled menu rows keep the focus.
- `backlog-44-35`: an awaited lowering counts as held only up to a log's last whole entry everywhere (`note_log`, `Roots::behind`, `KeyBook::appended`), tested through `Peer::answered`; a stash holds its objects (through the outbox offline) so collection keeps them, and a part writer notes the ledger only after its second look, so a crash between them leaks rather than collects.
- `host-adapter-5e1ab`: be-host-blocks, a crate with no beui, wgpu or V8, takes the leaf modules of an editor's block serving (heads, members, published, cuts); be-host-runtime's serving state moves into `Instance::blocks` and `Instances::serving` (renames only), ready to move.
- `backlog-7-offline-seals`: a merge over seals made offline trims the journal to the newest waiting seal (held and uploaded through `Peer::brought_in`); the server takes, for a merge, any commit the publish holds as a journal base and retention keeps merges holding it; `journal_for`'s seal walk is gone. Also a test race in `a_seal_made_while_a_join_holding_kept_edits_is_held_lands_each_edit_once`.
- `backlog-36-frame-deliveries`: input, actions and editor events come with a frame on every host (Run::queue, Outbound::comes_with_frame; be-sdk asks none for them), stated in the WIT.
- `backlog-43-loose-ends`: a remounted view keeps its frame; FrameChild follows takes_frame; a terminal host forwards keys sent in a handover to the one that writes, only from members that may edit.
- `controls-composite-item-2`: Button steps 4–6: one RovingFocus, SearchList on roving, Link its own component (Enter only), Button takes a role and typed state rather than a raw accessibility node.
- `backlog-12-large-folders`: the outbox is indexed by block, so a re-read listing reads only each block's own waiting operations.
- `backlog-17-carry-announcements`: a Reorder says a row from another list where it lands; a row the list declines is said nowhere.
- `gpu-lost-device-pipelines`: an async pipeline on a lost device resolves invalid rather than refused, as WebGPU does.
- `file-tree-icon-drags`: tiles in the file tree's icon views take drags as rows do (TileGrid drag_over/drag_end, TileDrop), through a wrapping Interactive.
- `backlog-41-styled-only`: styled Pressable; crates outside beui name no unstyled layer (be-tool-fix-rust-source check); HTML core gives focus up on request. Visual: paint-review tiles lose the hover accent border; the file tree's crumbs fill on hover.
- `host-adapter-4g7g2e`: more of be-host's UI under the root: whole grafts of left-out surfaces, the frame-taking child's view, placed-window focus memory, one focus path (the root walks reports and relays them as its shell's), system Back to the topmost screen, the more card.
- `datetime-out-of-unstyled`: dates live in be-lib-datetime (no clock; callers read the frame's wall clock), so be-tool-cli and be-sdk-ui-database no longer depend on beui; the unstyled check's datetime exception is gone.
- `host-adapter-5e1c-5e1d`: an instance's block serving is its own Serving (own mail desk, the ServingHost trait for what the host keeps) and moves into be-host-blocks.
- `unified-serialization-prototype`: be-wasm-schema (one format of our own with a schema.lock, a must-understand bit, fixed-width one-copy encoding, a nesting limit and a fuzz target) and its plans: unified_serialization, a_component_model_boundary (the wasm boundary in WIT, answered in the canonical ABI), deferred/compression. Nothing uses it yet.
- `beui-layers-plans` (PR #1019): what each beui layer is for (VISION.md), decisions (unstyled styled by composing parts, touch claims as core arbitration, a semantic styled API, the native tree stays reactive), and plans: beui_core_contract, beui_tree, beui_input_in_unstyled, beui_layers_in_unstyled, beui_core_split, beui_unstyled_parts, beui_styled_semantic, deferred/tui. Reconciled with §41: the lint already checks `unstyled::`; the unstyled press recogniser is `Press`, apart from styled `Pressable`.
- `tools-test-parts-paint-accept`: `buck2 test` runs a run_apart test as its parts (be-host-runtime's no longer times out), and be-lib-paint-accept is the one acceptance of paintings for verify and `./scripts/test --update`, which now skips and names stale paintings. The bootstrap half goes live only once CI publishes a release and its pin lands.
- `host-adapter-5e2a1`: an instance's role is held once (file saving and links go through ServingHost); an instance's state apart from its screens and blocks is be-host-blocks' InstanceState (5e2a–d sliced in the plan).
- `host-adapter-5e2a2`: an instance's state lives in Serving's per-instance entry; Serving holds everything of a forwarded instance but its screens.
- `canvas-text-draft`: a new canvas text box is a local draft until its first keystroke writes it, so an untouched box leaves nothing and peers see nothing; one undo removes the box and its typing.
- `reorder-parts-only`: Parting, one primitive that opens and closes a gap between rows, shared by Reorder, Tree and TileGrid; moves reach the glides through a memo, so no effect order is relied on; tree rows and tiles lose an inert drag wrapper. Visual: the Reordering demo page gains a Parting sample.
- `host-adapter-5e2a3`: a pass's opening and telling of each instance is Serving::tell (be-host-blocks serving/telling.rs), with what only the screens know handed in.
- `host-adapter-5e2a4`: what an instance tells the shell of its dialog, card, pick and artifact is kept by Serving::shell_message.
- `host-adapter-5e2a5`: what an instance did is raised through one ServingHost::emit (a ServedEvent); Serving takes every shell message but the screens'.
- `host-adapter-4g7g2e-7`: a presenting editor stops presenting when it closes or its app stops; a Present after close or a failed present leaves presenting off; a hold withholds every message but hello, shutdown and unanswered, and nothing is forwarded while held.
- `host-adapter-5e2a6-1`: Serving serves an instance's dialog, artifact, renders and published calls (19 methods moved from be-host's instances).
- `host-adapter-5e2a6-2`: Serving keeps the person's focus, what the host publishes and each instance's unshown web views, and serves dialogs, creation commits, reveals and debug calls; 5e2a is done.
- `canvas-text-draft-2`: an unwritten canvas text box stays local; a text area's width is measured from each row's own geometry (linear layout).
- `file-tree-thumbnails-1`: the thumbnails plan; a root's previews are pictures their placer draws (the host offers the preview's texture to the placer, `ChildPreview::Composited` is gone); the web still waits.
- `host-adapter-5e2b1`: Serving reports the children's statuses a root reports and keeps each instance's view and size (in be_lib_geometry types).
- `unified-serialization-1`: be-wasm-schema descriptors, golden bytes and lockfiles; enums open unless `#[schema(closed)]`; compatibility rules decode what they allow (newtype lists, no set widening, the root's wire fixed, retired ids skipped, first descriptors keep their path); the account block's shared heads, share links, pins, kept contact links and notifications in the one format.
- `beui-core-contract-1`: one `Core` trait in beui-view that both cores implement, with a props struct per base node.
- `beui-core-contract-4`: `sort_in_document_order` on both beui cores (arena paths natively, compareDocumentPosition on the web).
- `host-adapter-5e2b2`: Serving runs an app's pass over its instances (stack changes, openings, kinds, wants, tell) and keeps the client, block types, waiting and shell state; the screen side answers through a `Screens` trait.
- `host-adapter-4g7g2e-9`: the root relays an editor's copy to its host's clipboard, with checkout ids translated.
- `frame-latency-1`: input waits for a frame run ahead's redraw and timers are fine on Windows, rounded rects draw without trig, a root's frame tells the clock when settling ended so deadlines fit 240 Hz, and a redraw runs a frame only for a timer that came due while held.
- `frame-latency-2`: raw device events only while the pointer is locked (one WM_INPUT per mouse report on Windows otherwise), and an app finds what overflows only when the host asks for paintings. To check by hand on Windows: Shift, AltGr and Pause with raw events off.
- `windows-stack`: Windows binaries link with an 8 MiB main stack like other platforms; a debug be-host overflowed Windows' 1 MiB when clicking away from the + New picker.
- `host-adapter-4g7g2e-10`: an editor's view travels as `screen-request.view-frame`; `EditorEvent::ViewChanged` and `place-content` are gone, the root computes a placed child's view itself (the canvas-in-a-canvas 6 px shift is fixed), a pan relays out only the moved editor, and fit and pan on a frame-taking child run under the root.
- `beui-platforms-collections` (from #1020, docs): plans for beui's platforms as a stand-alone window library, the DRM split, Space in a guest, and one Collection root for trees and grids; client-side decorations and several desktop windows set aside.
- `beui-tree-2`: KeepAlive and Kept's body move into beui_tree::keep (beui-view keeps only the portal), three more trees (mock DOM, markup, value rows, scene graph) built over beui-tree with a guide section on building one, and CountZero merged into CountZeroOrOne.
- `beui-insets` (from #1021, docs): a plan for insets: a container's padding is offered to children, which take it with TakesInsets to reach edge to edge; replaces Scroll's bleed and Bleed and the root's safe-rect shrink.
- `host-adapter-5e2c`: Forwarded drives Serving with no Instances and moves into be-host-blocks, sharing Serving::close_all; the editor calls' types move into be3:stack/types and be3:stack takes the editor calls (5e2b3, 5e2b4, close_all, 5e2c).
- `frame-latency-3`: the overflow test fails an app hook that answers nothing, and the code says why overflows have two paths.
- `beui-tree-3`: a KeepAlive keys its kept entries by child type as well as key, so two child types under one key keep separately.
- `host-adapter-4g7g2e-12`: a presented canvas tells its size, so the root fits its slide to the stage; a presentation leaves the workspace under it out of the frame.
- `host-adapter-5e2d-5f`: the stack's instance serves the editors it opens and lets them go (`let-go`); a guest's http send fails at once; the apps' catalog moves to be-host-blocks. HostCore keeps the block stack's state in StackState (commands, organizations, sign-in, reauth), and the host state splits into accounts.sqlite3 (the stack's) and host.sqlite3 (the host's).
- `host-adapter-5f-review`: the review's optionals on 5e2d and 5f: guides name accounts.sqlite3; account_switched reuses organization_opened; one editor choice over one list; forgetting the device's state tries both files and reopens both.
- `host-adapter-5f2`: the block stack's state takes its letters at a desk of its own, delivered before the host's; signing out at the server is a StackEvent the host does.
- `frame-latency-4`: a host frame steps the root again for answers it served (weighed by the root's own work, once while drive presents late); a root's own surface and the root window redraw only what changed; an app's present names what it changed; native app textures grow in steps and hosts show the canvas part.
- `host-adapter-5f3`: from claude/host-adapter-5f c4045679..538ba007: the host's views of contacts, invitations, members and share links apart from the stack's state; the organizations' cache is the stack's, its web keeper the host's; each stack letter is acted on before the next (deliver_within).
- `frame-latency-5`: from claude/frame-latency-fix-2 88b47267b..8195ef94c: the root window keeps a frame's layers that showed nothing anew and grows a changed part by a surface pixel; texture quads sample no nearer their edge than half a texel; be3:gpu's `changed` must name all that changed; a canvas grows in steps only while resized and settles to its own size after 30 presents.
- `beui-layers`: from claude/beui-layers-unstyled 8ea292c83..91cd8a965, steps 1–3: beui's layer policy is written once in unstyled and the cores only report what their layers hear; overlay presence, OverlaysWithin and Window move to unstyled over a base WindowLayer; a scrim is a Backdrop placed in an overlay's content; HTML stacks as natively; apps and hosts reach these through styled; a modal dialog shown again on the web stays shown.
- `file-tree-rows`: from claude/file-tree-rows-2 67797cad2..4a00f8791: a listing's ids change only when its blocks or order do; the files pane's rows are a KeyedStore, a rename derives only its own row and an edit inside a section runs no build; a folder sorted by size reorders as a child grows; plus frame-latency eae9a89ce (why every root pass draws the root's own surface).
- `host-adapter-5f3b`: from claude/host-adapter-5f 3f7dcc10..c7c63c44: new crate be-host-core (no beui, wgpu or V8 in its wasm build) holds StackState, its desk and the stack halves of contacts, invitations, members and share links; the secrets a root asks for are made there; invitations' links stay behind has_link.
- `file-tree-thumbnails`: from claude/file-tree-thumbnails-2 1de61ecb..69946118 (rebuilt from claude/file-tree-thumbnails 586ced89): the file tree's tiles and a root's previews draw from kept thumbnails; readers without Edit keep them on the device, gated on current access and forgotten on revoke; pictures live in their own refs table; a thumbnail keeps only the painted part of a preview's surface.
- `host-adapter-4g7g2e-18`: from claude/host-adapter-4g7g2e-18 up to 011c6674 (-13..-17 rebased plus review fixes): the keyboard is handed on into a new session's filling child; windows forget kept focus when they close; a root's frame settles again after awaited frames; assistive technology acts on a root's and its apps' nodes through input.act. The verify's one failure, be_root…moves_the_keyboard_between_views_with_f6 (root frame past its deadline), is on the base at the same rate (2/50).
- `offer-painted-region`: 78ae36e7d from claude/offer-painted-region: a live preview's picture holds only what its surface painted (copy_texture copies the painted width×height, clamped to the texture).
- `frame-latency-followups`: 3277d801f: tests for the root window's damage at a fractional scale and for a growing canvas keeping its larger textures. Verify flakes (pass alone): a_type_module_mid_step_keeps_the_instance… (sandbox Timeout under load), an_edit_kept_across_two_crashes_lands_once… (late add numbered).
- `beui-layers-unstyled`: claude/beui-layers-unstyled-2 48805f121..d9f17cb38 rebased: Window takes on_dismiss and registers on the layer stack; a Window blocking its owner is modal to its owner alone; Selectable moves to unstyled over beui_view::selection, the long list reports facts (previous keys) and the selection decides where its ends go; Overlay and WindowLayer go through Backend with OverlayProps (core contract). The layers plan is built and deleted.
- `history-per-key`: claude/history-per-key a7142d026..50aa4e76f: a block's held history is walked only past where the last walk reached (missing commits re-asked, done rebuilt from kept entries, up to 16 blocks, the least recently listed let go), and decoded commits are cached once, bounded to 32 MiB by their encoded size; forgotten commits are never served from the cache. Per-key store time 36 ms → 8 ms offline. Verify's one failure was the F6 root-frame hang, since fixed by `f6-hang`.
- `file-tree-thumbnails-3`: claude/file-tree-thumbnails-3 e852657d..6a871fc6: a readback over the thumbnail's size is refused; a thumbnail drawn again with the same picture seals only its header (reading only the old header first, written whole when the old one can't be read); the plan moves into guides/blocks/host.md and decisions/a_thumbnail_is_a_block_its_block_holds.md, keeping only the web item; a live preview's picture kept on save was rejected.
- `root-clock-stopped`: c30601f8 + 80f2698e from claude/host-adapter-4g7g2e-18: under a stopped clock the root holds what an app sends after its frame was answered (be-sdk-root `Deferred`) and takes it in as its next frame starts (`frame-request.clock-stopped`); a stopped app's held frames go with it. The step-on test runs under the root, 0 of 50 differing (24 of 50 before). The verify's accepted change to be_root_lands_a_file_dropped_from_outside_on_a_canvas.paint was a pre-existing flake (3/50 on the base: the card snapshotted before its first size) and was not taken.
- `host-adapter-5f4`: step 5f4 of the host adapter, rebased on the thumbnails; thumbnail requests use the matched refusal when no stack runs.
- `history-panel-delta`: the History panel takes only what changed of a block's revisions and builds only the rows in view.
- `beui-input-1`: one finger claim settled by one rule on both cores; claims honour their area; hold listeners only where a hold lifts.
- `canvas-first-size`: an image tells the size it wants from its preview too, so a dropped image's card takes its first size (fixes the drop painting flake).
- `history-delta`: the server lists a block's history as what changed since an opaque cursor (per-block numbering, database instance and block generation); the client merges it into a small LRU cache.
- `scroll-copy`: a scroll is copied on the GPU by whole pixels at each presenter's scale, on app, root and DRM surfaces, and painted again where a copy can't match a full repaint.
- `beui-fuzz`: seeded input fuzzing of beui-demo, with the reactive scope frees it found.
- `beui-test-diagnostics`: a failed paint check names the node and the nodes it is in; an app's unmap waits for its map in flight before reaching the device, and a failed map leaves the buffer mappable; what a copy of a move takes moves to beui_core::pixels.
- `test-flakes-search`: be-host-stack tests wait on explicit signals: the compaction test for its note to be sealed and its own parts collected; the replica-export test for its replica to wait on its head's objects.
- `dark-hover`: Dark's hover token stays apart from the control and shade fills it sits on.
- `inspector-frame-profiler`: a styled BarChart, chart colours in the theme, and a frame profiler in the inspector's Perf tab that names the bar pointed at (#456).
- `palette-move-lift`: the palette lists Move only while a source can lift.
- `no-final-downloads`: a build leaves what it built on the build server unless asked for it (`-M all`, `--out`, `run`).
- `keystroke-frames`: a stopped clock's frame waits, natively, for the root's apps to finish the steps they were sent or woke for.
- `host-adapter-4g7g2e-20`: Ctrl+V pastes into the editors the root embeds, read in the formats the focused surface takes and landing only while it has the keyboard.
- `frame-profiler-nits`: the profiler shares a frame snapshot without copying it again and compares it by pointer, and a test keeps the chart palette apart for every eye.
- `two-devices-presence`: two devices of one account each see the other's selection under the root; a screen reader hears an excerpt of others' long selections and nothing of a masked field's (#529).
- `lost-blob-any-exit`: a lost blob restarts buck2's daemon whatever exit the failing command gives.
- `open-push-clock`: Android push reads the frame clock for its times, and a pushed block's receive is documented.
- `host-adapter-5b`: on the web, an instance's timers, network and files are served in its own worker.
- `f6-hang`: a guest task is polled once per wake with one waker for its life, and an export takes its task number before its first poll, so the root frame no longer hangs.
- `open-push-clock` follow-up: the Android push receiver reads the stack's clock too.
- `serialization-convert`: claude/serialization-convert ca17bf5dc (52 commits, rebased on ee1c44913e): every protocol (be3:stack, be3:root, capabilities, block-type, keys, manifest, preferences, ui-types, be-sdk-api, the server's) defined in Rust in be-wasm-schema's format, numbered by one interfaces.lock; the refs database's tables in the same format; answers, frames and stream items holding secrets zeroed on both sides; pairing bounded to five answers and one new asking in two seconds. Verify's one failure was the web root's page test timing out under load (backlog §50); it passes alone.
- `materialize-again`: `.buckconfig` no longer sets `materializations = deferred_skip_final_artifacts`, which had kept what BXL scripts ensure off the disk (verify's autofixes and paintings, buckify's facts) since `no-final-downloads`; this verify applied the autofixes it had skipped. Builds whose outputs go unused pass `-M none` (guides/buck2.md, backlog §49).
- `canvas-drop-flake`: claude/canvas-drop-flake aaff9dab2: the infinite canvas and the map place a dropped file where it is dropped, not at the last hover point (an old egui-era workaround); that was the canvas drop host test's flake, which 920290db1's presence change had made frequent (about 30% → 0 of 48).
- `merge-toward`: claude/merge-toward 53c182190 (extracted from #665, which is not merged): be_block_model's `Document::changes_to` (a document's whole-state edit as the smallest changes) and `merged_toward` (a hand edit merged into a document typed in since, refusing only a long line both changed); equal to `Document::merge` when nothing conflicts. Whole-state splicing per region is backlog §53.
- `host-adapter-5f5d`, `host-adapter-5g1` (on convert): claude/host-adapter-5g-on-convert fbe73eb2a5: the root opens pages through its host and the stack's instance hands its pages over; one notice shape; the stack's instance answers a host's push calls, holds the host's settings layers (in be-host-core) and takes their writes as base-and-wanted differences, keeps a layer's writes once its block is named and says once why settings stay unread; the root reaches the block stack one way. A guest's V8 stack limit is set after every lock to the thread's stack end plus min(2 MiB, a quarter of the stack). be-wasm-sandbox-host's mid-step type module test hangs about 1 in 200 under load: an existing race, being fixed on claude/sandbox-step-race.
- `canvas-drop-followups`: claude/canvas-drop-followups 0780781694: the canvas drop host test checks where the card lands; a canvas test of the drop-to-world mapping; `drag_files` in guides/testing_a_gui.md.
- `a11y-duplicate-child`: claude/a11y-duplicate-child 62a58af8d2 + the sandbox pump fix e963d59783: the root's accessibility tree is published once a host frame (the Windows "TreeUpdate includes duplicate child" crash); an app's tree that is not a tree, or that accesskit's consumer or adapters could not take, stops that app or is sanitized, never its host: selections and line links decided against the tree sent, runs are leaves, an empty run only alone in its text, moved runs renumbered, no text selection offered without runs, depth capped at 256, every step linear. Five review rounds. Backlog §51 (a view's per-view split), §52 (Reload under own UI), §54 (catching adapter panics). be-wasm-sandbox-host's pump rereads its condition after each turn (the mid-step hang, 2/400 → 0/400). Verify's one failure was be-sdk's wasm `a_map_still_pending_when_its_buffer_is_unmapped_fails` (passes alone; flake).
- `beui-input-2`: claude/beui-input-2 2535090: presses move into unstyled (plans/beui_input_in_unstyled.md step 2). Interactive's on_click/on_click_at/on_press/on_secondary_press/on_middle_click are gone; one mechanism prop, `presses: Prop<Presses>`, drives touch reach, owners and arming, secondary routing and the middle stop in both cores; `unstyled::Press`, a value, recognises clicks, counts, secondary and middle from the owned pointer stream, once for both cores; ~145 call sites moved. On HTML every owned press ends once (a cancel when no click follows; a finger waits 300 ms of frame clock for the browser's click), and a finger's hold is timed on the frame clock. Middle presses go to the innermost taker on both cores. Shared `press` script on both cores.
- `flake-map-pending`: claude/flake-map-pending 7aef7f7: be-wasm-gpu-guest's waiting poll settles until no map or submitted work waits, as wgpu's does (be-sdk's map-pending test, 272/400 → 0/400); three empty waiting settles in a row assert in debug and return in release.
- `flake-web-root-page`: claude/flake-web-root-page 738c2ff: dylink.js checks a library's identity with crypto.subtle (no copy into the shim; a root's first load 2.4 s → 1.4 s, every app worker too); the web root page splits into :web-test and :web-test-linked sharing one linked root (20–24 s → about 6 s each). Backlog §50 removed.
- `host-adapter-5g2`, `host-adapter-5g3`: claude/host-adapter-5g3 cb3470a297: a root reaching the stack through its instance (`reach_instance`) shows the instance's core view and notices beside the host's, opens its sign-in pages, and relays the host's settings (settings-blocks, apply-settings, settings-writes; be-host only serves them until the switch); every watch is per instance from seen 0, a root lets go of the instance it reached before (nothing keeps it alive), and writes that reach no instance are refused. be-host-base's `hand_over_accounts` moves the device's accounts into the stack's directory, crash-safe (unused until the switch).
- `host-adapter-5g4a`, `host-adapter-5g4b`: claude/host-adapter-5g4b 9b5915b6ab: the stack's instance starts its own block stack for the open account and organization (be3:stack `start` takes no account; secrets stay in the instance), as be-host's frame does; sessions and profiles move into the stack (RootSettings and the session state in be-host-core's StackState; core-view and core-command carry them; host-view and host-command lose them); `StackState::ensure_settings` sets the guest flag before root settings are made, from every frame; a local account is Saved once its outbox is (no 30 s "Syncing" after every edit); be-host's own Sessions-on-an-organization now stays on the Sessions screen.
- `host-adapter-wake`: claude/host-adapter-wake 38dbf991f9: be-wasm-root-host steps the root again when a call it made as it drew its frame is answered at once (the answer had waited for the next unrelated wake, ~10 s for a dismissed notice); making a session or a profile says first whether the account is a guest.
- `beui-input-3`: claude/beui-input-3 f6b9079338: drags are recognised in unstyled (plans/beui_input_in_unstyled.md step 3; decisions/beui_drags_are_recognised_in_unstyled.md): the hold is a claim in the core (FingerClaim.hold, PointerStage::Held), settled once per finger on both cores (a keeper keeps it and the other owners are cancelled; else secondary-press takers hear Held; else nothing and lifting clicks); the HTML core hears an owner's moves from a window listener and captures on an owned Move; unstyled `Drag` and `DragSource` are Copy values like Press (threshold per pointer kind, every_sample, repeat on the frame clock only while repeating, velocity at the end); Press gains on_pressed_change and on_cancel; 92 Interactive sites migrated and the old drag props deleted from Interactive, beui-view and both cores; owners hear Up innermost first; beui-demo gains a Drag sample.
- `host-adapter-5g4c`: claude/host-adapter-5g4c 39c4245dee: block reads move into be3:stack for a root that reaches the stack through its instance: `block-names`; a `block-types(seen)` watch (the app catalog, debug templates and staged apps) merged by the root with its host's `program-editors(seen)` (catalog hearings end and forget on restart); `find-blocks` and `open-block` (quick open's ranking moves into be-lib-rank; block placing and reveals into be-host-blocks, shared by be-host and the instance); `thumbnail` and `keep-thumbnail` in the stack, with `offer-thumbnail` and `keep-picture` on the host's GPU (a picture is encoded before it is offered); the host's own `block-types`, `thumbnail` and `keep-thumbnail` stay for Reach::Host until 5g6; the root's owed step is asserted directly in the wake test.
- `beui-input-4`, `beui-input-5`, `beui-core-contract-1`: claude/beui-core-contract-1 dc3c8d2e: the wheel latch moves out of the native core into unstyled Scroll (decisions/beui_wheel_latch_is_unstyled_scrolls.md): Interactive gains `takes_wheel`, a core claim that hears every wheel over it first on both cores (a capture-phase listener on HTML); Scroll latches while it takes a moving wheel, keeps the latch while fingers rest, and lets go on its frame-clock timeout, past the slop or on leave; a latched Scroll keeps wheels from an editor carried under it, and a wheel it declines is forwarded; a wheel over a scroll's overlay bar now scrolls it (it reached nothing once the bar showed). The input-in-unstyled plan is closed (guides rewritten; Interactive keeps 40 props, none of them recognisers). Interactive now goes through `Backend` with `InteractiveProps`, so a prop a core forgets fails to compile; plans/beui_core_contract.md is folded into guides/beui/core.md.
- `beui-core-split-1`: claude/beui-core-split-1 d1f7b5a8e8: the first six slices of plans/beui_core_split.md take services out of beui-core's `Document`: its platform requests (clipboard, share, paste, file dialogs) and test ids are `Requests` (`requests.rs`) and `NodeTestIds` (`test_ids.rs`), its timers are `FrameTimers` (`timer.rs`), its actions (hooks, published groups, window hosts) are `DocumentActions` (`actions.rs`), its preferences (theme, motion, colours, layers) are `DocumentPreferences` (`preferences.rs`), its input state (focus, keyboard, modifiers, pointer) is `DocumentInput` (`document_input.rs`), and its component records are `NodeComponents` (`component_records.rs`); the input state's formerly public fields are crate-private (read focus through `focused_node()`, the pointer through `native::last_pointer`), all crate-private with the public API unchanged (`Document::timers()` and `next_timer` had no outside users and are gone). Context is split the same way, starting with its input and screen simulation as `Simulation` (`simulation.rs`), its clipboard, share, paste and file-dialog requests as `ContextRequests` (`platform_requests.rs`), its windows as `ContextWindows` (`context_windows.rs`), its drive queries and accessibility as `DriveQueries` and `ContextAccessibility`; the window logic itself (window states, the shown windows, reports, layer targets) is now methods on `ContextWindows`. The paint verifier and the paint flashes moved out of beui-core into a new crate, `beui-devtools` (`PaintVerifier`, `Flashes`), behind two hooks in beui-core: `PaintTools`, installed per thread with `install_paint_tools`, and `PaintFlashes`, set with `Document::set_paint_flashes`.
- `host-adapter-5g4d`, `host-adapter-5g4e1`, `host-core-test-isolation`: claude/host-adapter-5g4d-on-21837 54d842b7b2 + claude/host-core-test-isolation 387da3d2af: the stack's instance acts on what its editors raise (blocks, dialogs trying the asker's app first, undo, leaving), queued per `StackEditors` behind a seam its tests drive; an editor that closes itself is asked about by what places it; the stack keeps the access a block is simulated at, which the shared serving applies to be-host's editors, a root's and the instance's alike, and which caps every gate reading `access()` (editing, hosting, joining), going with the last editor showing the block and redrawing be-host's own; artifacts and their sessions' states move to be-host-blocks (`Artifacts<S>`, guides/blocks/host.md "Artifacts"), as does the hosting state machine (`Hosts` behind a `HostRunner`, be-host keeping only its runtime runner); a stack started anew forgets the guest flag and any simulation, so be-host-core's tests no longer depend on their order.
- `compaction-test-sealed-head`: claude/compaction-test-sealed-head 14bc242ba0: be-host-stack's `a_compaction_let_go_leaves_nothing_once_the_idle_host_collects` (2 of 12 failing) searched before the note was sealed, since "nothing unsealed" could pass before the replica counted the typed edits; the test now waits until the note's head has moved past the one it was made at (a seal, which queues the block for search under the same lock) as well; 26 of 26 runs pass.
- `host-adapter-5g4e`: claude/host-adapter-5g4e 50da68a626: host components run on the stack's instance as headless editors: `be3:stack` gains `headless(seen)`, `open-headless(instance, key)`, `headless-failed(key, why)`, `core-view.hosting` and `core-command.stop-hosting` (the host-protocol versions marked `// 5g6: remove`); the stack's editors run the shared `Hosts` through be-host-blocks' `instance_host` runner, opening a headless editor only in an instance of its own app, and a failed one is marked failed and unlisted; the root spawns each listed one as a screenless `Embedded`, reconciles them every frame and frames them by that frame's deadline, lets go of and reports one that fails, crashes or never loads, respawning it only once listed anew; be-root's menu stops the blocks the instance keeps hosting, and its Running Apps lists the headless apps.
- `beui-core-contract-5`: the beui-view `Backend` trait also carries measuring and every node service, so it is the whole contract between the cores; document order sorts in linear time.
- `file-tree-thumbnails-2`: the thumbnail block type, held by a block's `THUMBNAIL` metadata reference; it takes exactly its block's access, never moves off its block and takes no share link or ownership offer; search, block files, duplicates, snapshots and `be sync` leave it out.
- `beui-tree-1`: the component crates drop `extern crate` aliases that `view!` and `#[component]` no longer need.
- `unified-serialization-2`: contacts, kept contact links (open, keeping a later build's entries as they are) and pairing messages in the one format.
- `members-private-2`: only an administrator is served the organization's whole log; an editor is served a proof path, so members no longer see every other member through it.

Landed on 2026-11-22 in one verify: signed logs 5b (`signed-logs-5b-10`), `backlog-keys-10b`, `block-rows-guard` and hosted blocks 4d2 (`hosted-blocks-4d2-5`).

**Decided by the maintainer, not yet built:**
- An owner transfer needs an accept step: the new owner accepts before ownership moves.
- Windows the Windows host restores at start get window chips in the desktop bar, like any other window.
- Members don't all see the whole member list.
  - Today `list-members` (`Store::list_members`) already gives the whole list only to administrators; any other member gets only the agents it made.
  - But there is a leak: a block's creator holds Manage on it, so every member who has made a block is served the organization's whole access log, and that log names every member (guides/blocks/keys.md, "Who is served what", left open there).
  - To build: narrow what a block's creator is served of the organization's log, for example a proof path of its own right, so that the log no longer reveals the members.
  - The personal organization is unaffected: it holds every account but has no log.

**Follow-up owed on landed work:**
- block-rows-guard: also guard the other columns that name a block (`access_log_authorities.above_id`, `block_edges.reference_id`, `blocks.parent_id`), or document that `forget_blocks` takes whole subtrees made by an account that holds no links.

**Hosted blocks 4e and step 4's acceptance** (plans/hosted_blocks.md): stacked on 4d2-5, which is now on this branch, so rebase both onto this branch's tip. Neither is verified.
- `claude/hosted-blocks-4e-2` @ a06baa44 (review: NOT READY). Still to do from the review:
  - refuse up front without Edit;
  - print "hosting" only once `seen.hosted` holds the block;
  - a second Ctrl-C exits at once;
  - hold the data-dir lock for the stack's whole life;
  - wake on `lease_revision` instead of a 250 ms tick;
  - the standby comment;
  - key the cache by account;
  - the S1 race, in the backlog or fixed.
- `claude/hosted-blocks-acceptance-2` @ 349d920f, on 4e-2 (not reviewed):
  - The closing test `players_carry_on_with_the_next_host_once_the_first_closes_the_world`, with two raw-peer players (the new `Server::player`) who hear and are answered by the next host.
  - The host menu's kept row says "Hosting here now" or "Kept here, standing by"; the painting `the_menu_lists_what_this_device_keeps_hosting_with_stop` changed.
  - Two 4d2 races fixed:
    - `Replicas::rejoin_block` skips a closing replica, so a reopen no longer waits forever;
    - `hosting::heard` takes Host only while the replica is open.
    - Stress went from 5 failures in 8 to 0 in 12.
  - The `a_joined_channel` flake fixed in its helper: the new `take_member_events_until` and `take_channel_events_until` wait on the page's own record. It went from 10 failures in 32 to 0 in 32.
  - Not yet written: unit tests for the stale Host after leaving, and for rejoining while closing.
- Not reproduced: an edit stuck at "1 submitted, not yet numbered" after a sibling device switched organization, which the server never sequenced. A host-test attempt passed 22 of 22 runs and was discarded. Details are in plans/backlog.md §15 on acceptance-2.

**Built, not reviewed or verified:**
- `claude/flakes-server-runtime` @ 517b9857 (on 0628fbdc): two flakes fixed at the source.
  - be-server under load: two connections switching a new SQLite database to WAL failed with `SQLITE_BUSY` without calling the busy handler.
    - The new `be_block_sqlite_schema::use_wal` waits out the other switch and retries; be-server and be-block-client use it.
    - A deterministic test covers it, and guides/blocks/server.md now says to switch with `use_wal`, never the bare pragma.
    - It went from 5 failures in 800 runs to 0 in 1,200.
  - be-host-runtime in parallel: the two tests that panic on purpose symbolized a 360 MB harness's backtrace, about 300 MB per run, until the memory cgroup killed them.
    - `panic_guard::contain` now prints a contained panic as one line where be-host's hook isn't installed.
    - It went from 201 failures in 400 runs to 0 in 1,000.
  - guides/testing_a_gui.md gains how to repeat a crate's own test under load.
  - Handoff notes:
    - `Running::with_mail` still returns before the server opens its store;
    - other places drop a `serve_with_mail` result;
    - a plain whole-crate be-host-runtime run has pre-existing failures, which is why it is `run_apart`.
- `claude/journaled-edits-restart-carries` @ b1722b23 (on b5d4bcfa; review: **NOT READY**, one must-fix): restart carry (b), which removes the interim hold-and-reseal now on this branch.
  - At a due seal the holder restarts at once, based at the seal. Every replica rebuilds the content at the seal and carries each entry numbered after it onto the fresh commit with `LiveEdit::carry_over`. Journal replay does the same.
  - Removed: the wait for a full seal, `restart_short`, hold-and-reseal and `report_overdue_restart`.
  - Must-fix: when a journal's base isn't the restart's seal T, `replay_entry` counts the restart but applies the later entries to pre-restart content, silently mis-applying them. This happens when a lost seal's rebase leaves the journal on an earlier seal.
    - Fix it one of two ways: build the content at the seal from the entry's own state and commit, then carry, in `loaded`'s async path; or refuse and open on the head with an error.
    - Add a test for that journal shape.
  - Review suggestions:
    - a clearer `CARRIED_CLIENTS` comment;
    - a `debug_assert` that the log covers (T, S);
    - "logged" not "applied" in the decision's step 3;
    - a backlog link to plans/seal_states_go_by_part.md.
  - New tests:
    - a holder streaming faster than a seal;
    - a holder whose seal a peer outpaces, where a third replica opening on the journal must match both;
    - a restart on a seal the order moved past.
  - Docs:
    - decisions/a_restart_carries_what_was_numbered_after_its_seal.md is new.
    - The Restarts section of guides/type_modules.md is updated.
    - The backlog §7 entry is removed.
    - What remains of the plan is plans/seal_states_go_by_part.md: the 4 MiB ceiling when not alone.

**Work in progress:**
- `claude/flush-after-revoke-5`: fixes `a_publish_right_after_a_revoke_lands_without_waiting`, which stalled with "owes a seal: true, holds the lease: true, publishes unanswered: 0".
  - A flush answered while a block could still come to owe a seal, and nothing asked for that seal before the quiet spell, which a held clock never brings. Two ways, both confirmed with prints:
    - The edit waited in the lane behind the revoke, and the flush, which needs no block, ran and answered ahead of it (the test's own failure, which by now fails alone on the tip).
    - The block's replica did not hold the lease when the flush answered, and the lease came to it after.
  - Fix, in be-block-type-host: `Replicas::flushed` marks the blocks a flush answers on while they are unclean, unreported or not the lease holder, or every open block while commands sent before the flush still wait (`flush_waits`, until the worker's `lane_settled`). A marked block is asked to seal once (`seal_flushed`) when it reports a seal it owes and can make, or when a seal asked of it ends. Status reports and seal answers drive it, so it does not spin. A reload holding seals back clears `owes_seal` until it ends.
  - Tests in be-host-stack, each failing on the tip with the stall's signature:
    - `a_flush_that_runs_ahead_of_an_edit_waiting_behind_a_revoke_seals_it_once_it_runs`
    - `a_flush_answered_before_the_lease_comes_back_seals_once_it_does`
  - The stall report shows whether the replica holds the lease.
  - Dropped: the worker's `flushed_ahead` reseal, the earlier attempt test, and a guest-side re-ask (`seal_asked`), which raced the flush's own late keep.
  - `-6` on top, folding in the review:
    - A block's flush mark stays while its seal is asked, so an ask never sent or passed over is asked again. It also stays on a block that doesn't hold the lease, until a later flush. A replica opened while a flush waits on the lane starts marked.
    - `a_device_hosts_only_once_its_component_claims_the_lease` was flaky because the other device could leave before this device's rejoin. The test now waits for the rejoin's answer (`Seen::session_joins`).
    - Not fixed: a Host event held during a join can replay after the join's answer and override it. A trace showed a late rejoin answered "no one hosts", then a held event made this device host again.
  - Separate and not started: the counter-seal flake `an_edit_sealed_offline_onto_a_seal_the_server_lost_lands_once` ("never counted 5, last 2"). After reopening, the replica opened on the older seal and was never told the server's newer head, which looks like a lost head announcement.

**Not started:**
- Host adapter (plans/host_as_platform_adapter.md): 4g7a1 is on this branch, and no branch holds unlanded work. `claude/host-adapter-4g7a` (56ba435c) is superseded and can be deleted.
  - Next is 4g7a2, be-host's wording and layout:
    - be-root sizes to the window rather than the fixture's 400×240 `SIZE`, the fixed 152 pt `DIALOG_SIZE` and `MENU_BUTTON`;
    - be-host's titles and copy;
    - the menu's entries as be-host shows them, by the organization's role or company, with unsent edits only when there are some;
    - the core-view fields that needs: organization, role, escrow warning and sync.
    - Then re-accept the `a_root_opens_its_menu` painting.
  - Then come 4g7b–f, in order:
    - app views;
    - anchored views;
    - editors and the camera, with the focus chords;
    - desktop windows;
    - splitting drive's commands.
  - Last, 4g7g: be-host brings the host's pieces back under `--root`. The root becomes the default only once 4g7a2's layout and the host tests over be-host's src/ui pass with their paintings compared.
  - Open questions:
    - Bare `--root` runs be3.root, but only `:native` stages it. Whether `:dev` or a shipped bundle should stage it before 4g7g is undecided.
    - Some guest glue is duplicated between be-root and the fixture: the Notice→Toast mapping, answer-notice, and input/Embedder. Move it into be-sdk-root or be-sdk-beui-root if a third root appears.
- The deploy dry-run (`./scripts/deploy --dry-run`) and the Chromium web test.

**Dropped:** `claude/quieter-unlisted` (01e8bfb2), whose log quieting backrefs-4 superseded.

## Tracker rows to file

`./scripts/be` can't run here: the pinned bootstrap predates "download be unpinned", and only CI re-pins it. File these once it works:
- A one-off "1 submitted, not yet numbered" host-stack flake, not reproduced.
- A replica's online flag lags behind its connection's reconnect.
- A diverged replica's journaled edits after it closes (plans/backlog.md, 7).
- An administrator's new phrase can race a member's write (plans/backlog.md, 18).
- A mailbox target for letters a client sends on its own (server API 4b may add it).
- An `Editor::until_taken` test helper.

## Manual steps for the maintainer

Only what needs a person to do something. Some apply only once the piece named is on this branch; check the commit list.

**Deploy workflow, in order:**
- [ ] Generate an ed25519 SSH key used only for deploys. Uncomment the "CI deploy key" entry in `servers/common.nix` with its public half, land that, and deploy servers/api by hand (guides/servers.md).
- [ ] Create the GitHub environment `deploy`, with required reviewers, and add the secrets `BE3_DEPLOY_BUNNY_STORAGE_KEY`, `BE3_DEPLOY_BUNNY_API_KEY`, `BE3_ANDROID_RELEASE_KEYSTORE` (base64; without it, untick the APK), `BE3_DEPLOY_SSH_KEY`, `BE3_DEPLOY_KNOWN_HOSTS` (`ssh-keyscan api.be3.pfg.pw`, checked against the real host key) and `BE3_NL_TOKEN`.
- [ ] In the Bunny pull zone, send `Service-Worker-Allowed: /` on `/data/*`, and give `/`, `/index.html` and `/live/*` a one-hour TTL and `Cache-Control: no-cache` to browsers. Delete the stale `/web/downloads.html`.
- [ ] After the first deploy, load https://be3.pfg.pw and check that the service worker's scope is `/`, with a script under `/data/BUILD/web/sw.js`.

**Data:**
- [ ] Before deploying this branch, stop be-server and delete its data, and delete every device's data directory: the protocol, schema, seal format and local accounts all changed with no migration.
- [ ] After deploying, make the first account with `be-server login-link --auth-origin https://api.be3.pfg.pw --email YOU` on the server (guides/hosting.md). Passwords are gone, and sign-in codes are delivered only to the server's journal.

**Provider sign-in (OIDC), if wanted:**
- [ ] Register a web application for each provider, with redirect URI `https://api.be3.pfg.pw/auth/oidc/ID/callback`.
- [ ] Write the providers file next to the data directory, readable only by be-server (format in guides/hosting.md), add `--oidc-providers FILE` to the be-server service in servers/, and deploy.

**Checks only a device can do:**
- [ ] Android: install the debug APK and open an app to confirm guests run on V8. Install a UnifiedPush distributor (ntfy also needs `--push-host` on the be-server service) and run the push checks in guides/running/android.md.
- [ ] Windows: run `BEUI_LAYERS=space ./scripts/buck run //crates/be-host:native -- --desktop` and check that no window is captured until picked from a menu, that only a click in content focuses and locks the mouse, and that Ctrl+Alt+Space defocuses.
- [ ] Firefox and Safari: in a text area, check that a line just wide enough keeps its last word, and that a selected newline highlights at full height.
- [ ] After the first deploy, check that `be` downloads its apps and type modules from the release.

**Build server:**
- [ ] Cap how many host tests a NativeLink worker runs at once by memory, not only CPU. Under a full verify, a crowded worker starves an app's step for 10 s.

**Repository:**
- [ ] Re-enable the CI workflow. Only CI publishes and pins a new bootstrap (guides/bootstrap.md).
- [ ] Delete stale branches: `claude/headless-c-7`, `claude/headless-c-7-rebased`, `feat/menu-intent-typeahead`, `feat/menu-intent-typeahead-2` to `-4`, `fix/stack-test-flakes`, `claude/host-adapter-4g7a`, and other numbered branches whose last number landed.
- [ ] Optional: AGENTS.md's principle "No in-app reach to strangers" could mention that a share link also counts as an out-of-band start (decisions/share_links_are_an_out_of_band_start.md).
- [ ] Delete this file, then merge this pull request with **rebase**.
