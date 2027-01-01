# What an editor asks of the host

An app has no network, no file system, no block store and no key of its own:
the host is its only peer. Everything it cannot do itself goes through the
`Editor`, whose methods document themselves; this guide
covers how those calls work as a whole and the parts that trip agents up.

## Asking and answering

A call the host answers (`save_file`, `export_block`, `read_plain_file`,
`list_data`, `read_data`, the revision calls, ...) is an async
function of the host-services interface
(`be_sdk_api::host_services`; `fetch` and `open_url` are the
`network` interface's), made for the editor's own
instance, and returns an `Asked<T>`. Run it with
`editor.then(asked, answered)` (`creation.editor()` where a block is made), which
takes any future answering an `Option` (an `async` block awaiting several
`Asked`s): the answer reaches `answered` only if the asking scope is still
alive, and the returned `Task`'s `cancel()` withdraws the call. Closing the
editor cancels everything it waits on, and the host drops the work (a fetch
in flight, an export not yet made). `Asked::and_then` chains a second call on
the first's success.

A call that can fail answers `be_sdk_api::Failure`: `denied` (including the
host refusing the call outright), `unavailable`, or `failed` with a message;
its `Display` is the text to show.

In a test, `BeuiTest::take_requests()` returns the calls as
`be_sdk_test::HostCall`s, each answered with `answer(reply, value)`; fetches
are `take_fetches()`, each a `be_sdk_test::Fetch` holding the whole request,
answered with `respond(fetch, head, chunks)` (the body goes out in those
chunks, as the editor's credit allows) or `fail_fetch`, and the links opened
are `take_opened_urls()`. No test needs a real server.

Notes on particular calls:

- `fetch(request)` is the app's only network, on every platform: a
  `be_sdk::network::Request` (`Request::get(url).bearer(token)`,
  `Request::post(url).json(&value)?`) answered with a `Response`: its `head`
  (status and headers, whatever the status), then its body as it arrives,
  `chunk()` a piece at a time or `bytes()`, `text()`, `json::<T>()` whole,
  also whatever the status, so an API's JSON error body reads like any other.
  To want only a success, chain `Response::success`, which turns any other
  status into a failure: `editor.fetch(request).map(|answer|
  answer.and_then(Response::success)).and_then(Response::json::<T>)`. A body
  the host stopped sending ends with a failure, never as if it were whole.
  Dropping the `Response` aborts the request. The host refuses `http://`, and
  a host name the manifest's `network` does not list (`"*"` lists every one). A
  redirect is held to the same: natively each is checked before it is followed,
  and nothing is sent to a host not listed; a browser follows them itself and
  says only where they ended, so there the answer is refused after the request
  went out. A revision preview may only `GET` and `HEAD`, and opens no links. The host
  adds no credentials: tokens, their expiry and rotation are the app's. In a
  browser CORS applies. The block stack's instance sends it over the network it
  was granted (`net::fetch`, projects/be3/crates/be-host-blocks/src/serving/http.rs),
  which asks for gzip, unpacks it as a browser does, and reads the whole answer
  before the app hears its head: one longer than 64 MiB unpacked
  (`http::MAX_BODY_BYTES`), or not whole within a minute (`net::FETCH_TIMEOUT`),
  fails.
- The web is where CORS applies: `editor.page_origin()` (the
  opening's `page-origin`) is the origin of the page the host runs in, empty
  natively. An app whose service
  answers no browser page (boat.dev) says it is not available there rather
  than failing each fetch (`projects/be3/crates/be-app-boat`, which also shows an app
  holding its own key: projects/be3/decisions/an_app_owns_its_credentials_for_outside_services.md).
- `open_url(url)` opens an `http(s)` link in the system browser, or a new tab
  on the web; where the browser blocks a tab opened that long after the press
  that led to it, the host shows a notice whose Open button opens it.
- Files are picked with beui's own picker (projects/be3/guides/beui/components.md, Inputs and
  forms), which
  inside an app forwards to the host's. An editor waits on one dialog at a time; dropping
  what a pick answers withdraws it, so the next may be asked at once though the system's
  dialog stays open, and what is chosen in that makes nothing. A file type's editor replaces its block's file with
  `ContentFileReplace`, filtered by its `BlobFile::FILE_EXTENSIONS` and
  `MIME_TYPES`; its template's `file` makes one. `save_file` saves through the platform's dialog or as a
  browser download.
- `look_up(text)` is what be3's English dictionary says of a word, or of a few that are one
  ("give up"): each word the text is or is a form of, with its meanings. beui's texts ask it
  themselves ("Look Up" in their menus, projects/be3/guides/beui/text.md). The root answers
  (be-sdk-root's `dictionary`) from `english.dictionary`, the one file staged beside the apps, which
  it reads at the first word asked for and keeps
  (projects/be3/decisions/the_dictionary_is_be3s_own.md). `be-lib-dictionary` has the file's form and the
  rules for a word's forms, and `be-tool-dictionary` makes it from the archive pinned in
  third-party/dependencies.json. A new edition is `./scripts/deps update open-english-wordnet YEAR`, and
  the year in `be-lib-dictionary`'s `CREDIT`.
- `read_plain_file(block)` is a block's plain-file form from its type module
  (projects/be3/guides/type_modules.md); renders such as PNG or PDF are the editor's own and go
  through `save_file`.
- A drag between editors is a clip the root carries. A beui editor drags out
  what its `Carry` `leaves_as`, and takes what comes in with a drop site for
  an `Arrival` (`blocks()`, `files()`, `read::<F>()`, `action()`), which its board
  chooses among as for any carry (projects/be3/guides/beui/components.md, Carries
  and drop sites); be-sdk-beui's `drags.rs` turns the protocol below into
  those. While the pointer is over the views of the editor it was lifted in, or the windows it floats, the
  carry is that editor's own; once it is over none of them,
  `shell-message.drag` hands it to the root: the pointer that
  pressed, the clip, a label and where it was. The press ends cancelled in
  the editor, the root draws the label beside the pointer, and the view under it
  that takes the pointer (a main view or a dock view given the frame, never a
  bar) hears `surface-event.drag` with the point, the clip as it comes in, and the
  `DropAction`. Back over the source's own views it hears so too
  (`drag-over.own`) and draws the item again itself. `Toolkit::accept_drag`
  says whether it goes there, for the cursor, and `shell-message.dropped`
  answers each drop with where it was put, where the label glides, or none,
  when it glides home. be-sdk answers none for a drop its editor did not take in
  the frame that heard it, and a drop its app never answers is let go of by the
  next press. The source hears `drag-ended`, with what took it, if anything did.
- What an editor can open is dragged out as a tab too (`Carry::leaves_or_opens`), as a row of the
  files is: `drag-start.opens` numbers it, and the editor asks for it with that number
  as it is lifted (`open-request.lifted`), so that a quick drop finds it known, and says once it is let go
  of. The workspace opens nothing for that; its dock declares which tab it is, the
  one it has or the one it would be (`Workspace::lifted_tab`, `LiftedTab`). The root's dock takes it at
  the edge of a pane, in an empty one and in a row of tabs, before the views there hear of it
  (`be_sdk_root::Opens`, projects/be3/guides/beui/docking.md). The editor has no more to do with it once
  it is dropped: the dock moves the tab, or has the workspace open it. Held still where it has a place, it
  shows that once the dock knows the tab (`Embedding::hear_opens`).
- It ends with nothing dropped on Escape, once the source takes it back
  (its row went: `drag` with none), and when the source's app stops; a target
  that stops before it answers took nothing.
- The editor that takes a move does all of it; the source removes nothing. It
  asks the host to move a block, and writes an editor's own items in its block
  before it removes them from theirs through `Editor::content`
  (projects/be3/decisions/a_drag_between_apps_is_a_clip_its_target_places.md).
- The keyboard moves an item between apps by cutting and pasting the same
  clip; a carry it lifts stays in its app.
- `present(on)` asks for the whole window; the host may take it away (Escape,
  another instance on screen), so read `presenting()` rather than remembering
  what you asked.
- `occlude(rect)` tells the host the editor draws over children placed so
  far there.
- No call gives a child the keyboard: its placement asks for it
  (`ChildBlock`'s and `Subregion`'s `keyboard`, the protocol's `keyboard-ask`),
  and the host moves the keyboard at the commit that carries the ask, without
  waiting for the child's app (projects/be3/guides/apps/children.md, Focus).
- `be_sdk::agents::Agents` has `create(block, name)`, `rotate_token(agent)` and
  `remove(agent)`, which make, re-key and delete an agent that reaches only one
  block, the editor's own, one below it, or one the app made that still sits
  alone in the account's Unfiled (projects/be3/guides/tracker.md, A block's agent), for an
  app that hands its credentials (`BlockAgent::credentials`, the JSON
  `BE3_AGENT_CREDENTIALS` holds) to a machine of its own.
  `terminal_host_binary(arch)` answers the `be` of the host's own build for
  that machine and `terminal_host_build()` just the build it is
  (projects/be3/guides/terminal.md, A terminal host in a boat.dev sandbox). Removing an
  agent the server no longer has (`member-not-found`) answers success. The
  host denies them unless the manifest sets `"block_agents": true`, and
  refuses to rotate or remove anything but a block's agent the person made
  (`member.bound-to` and `created-by`); removing one no longer listed answers
  success without asking the server.
- `list_access`, `set_access`, `transfer_ownership`, `accept_ownership` and the share and contact
  link calls grant access or reveal who has it, so the host denies them unless
  the manifest sets `"sharing": true` (an app the person opened cannot share
  what it shows, or read its links, unasked). Any app may still open a block
  it just made (one it created in this run, answered once the server took the
  create and the block is still the app's: made by this app and account, so if
  the listing of such a block made on another device lands before this
  device's create is set aside, the opening goes ahead) to anyone inside
  (`set_access(ANYONE_INSIDE, View)`), as the editor framework does when it
  makes a settings kind every member reads (`ensure_block_kind`,
  `ensure_edit_kind`): that names no one. It is not airtight: such an app can
  still copy what it reads into a block it makes and open that one to everyone
  inside at View.
- A revision preview is a temporary, read-only block: the host isolates it
  from live updates and rejects edits from it and its nested editors.
  `preview_revision` answers a `RevisionPreview` (the `revision-preview`
  resource) that keeps it open; dropping it closes the preview, and the host
  closes one that opens after the editor let go. In tests,
  `take_revision_previews` and `take_closed_previews`. `list_revisions` marks the head the server read
  with the list, and history keeps one state a minute (projects/be3/guides/blocks/server.md).
  A version kept under a name lists with it (`Revision::name`): the name is sealed in its commit, so
  the host reads the few commits the server lists as pinned. A listing answers with those on this
  device; the others are fetched at once after it, and `BlockHistory::versions_read` goes up when any
  came, for the editor to list again.
  Asked with `since`, the sequence of the last `revisions-page` this instance
  took of the block, the host sends only the revisions new or changed and the
  commits gone (`ListedRevisions`, held per instance and block, at most 8
  blocks); any other `since` is answered whole, so two history panels of one
  block in one instance get whole pages.
  Restoring keeps the state it replaced (`Change::Replace`): the replica stashes what it shows as a
  commit named "Before restoring", unordered edits with it, which the restore names as what it
  `replaced` (`Entry::Reload`) and the order takes as a barrier. The next seal, made at once, takes
  that stash as its second parent and is pinned, so the server prunes neither; a listing shows the
  stash as a version of its own where it has a name or holds what no version beside it does. What
  was typed since, or numbered by another device, goes as the restore lands, and whichever replica
  holds the lease then keeps that as a stash of its own (`Entry::Keep`). A restore is made on this
  device whether or not the server answers, over edits it never answered too.
- Notifications to a block's members who have no connection open
  (projects/be3/guides/blocks/server.md, "Notifications") go with a signed log's entry:
  an append names what it tells them (`Along::announcement`: chat's sends tell
  the message's body, mentioning the author of the message it replies to), and
  the host sends it once the server holds the entry, whether an editor or
  replica is open then or not (projects/be3/guides/type_modules.md, "Announcements"). The host cuts the
  text to `be_block_client::MAX_NOTIFICATION_TEXT` and seals it under the
  block's key with the organization, the block, the sender and the time, so
  the server reads none of it; the device that shows it names the sender (whom
  the server vouches for) and the block itself. A member whose mode is
  `mentions` is told only of what mentions them. `Shell::mutes` follows
  the account's mode for every block, and `Shell::set_mute` changes one; the
  workspace's block menu offers them (Notifications: All, Mentions only, Off),
  showing a change until the host answers and going back if it refuses.
  `BeuiTest::take_announced` records what the editor's log entries announced.
- `Account::set_push_device(on)` turns pushes to this device on or off and `Account::device`'s `push` follows
  it (`Unsupported` on a host that cannot receive them, which is every host but the web build and Android); turning
  them on asks for the person's permission, so call it from their press. The settings list's
  "Notifications" switch is its one user (projects/be3/guides/running/web.md, push notifications).
- `Account::keep_storage(ask)` answers whether what the device holds stays kept (`KeptStorage`), asking
  a browser that may delete it to keep it first if `ask`, so ask from a press. The settings list's
  "Keep files in this browser" row is its one user.
- `be_sdk::shell::Shell` (share dialog, contacts, mutes, show and dialog requests, closing
  another editor, ...) serves the instance that draws the host's window, `placer::Placer` what is
  placed as a dialog, `account::Account` the settings, `StagedFiles` the files an app was staged with;
  no other editor has any use for them.
- The host's leave confirm and the shell's share dialog name the block in their
  own words, from the host's graph. Each passes the name through
  `be_lib_quoted_name::quotable_name`, which drops control and format characters,
  straightens every quotation mark and lookalike, caps runs of combining marks
  and shortens it on a grapheme boundary, then quotes it with
  `Phrase::quoted`, which isolates it for bidi (projects/be3/guides/beui/text.md), so no
  name can pass for the dialog's own words. Quote any name a person typed into
  the host's words the same way.

## Reporting a failure

An editor draws no error of its own for something the person asked for that
failed and that leaves nothing to show in place: a copy that could not be
written, a file that could not be read or saved, a block that could not be
copied. The SDK reports a failed `pick_block` and `paste_blocks` itself.
`editor.report_failure(message)` hands the message, written for the
person to read (a `Failure`'s `Display` usually is), to the host, which shows
it as it shows its own failures: a toast the root draws in the middle of the window's
foot (be-root's `guest/notices.rs`), whatever of the editor is in sight, clear of
what covers the window's edges, of the bars and of the controls at the foot that a page
marks (`keep_clear`; projects/be3/guides/beui/overlays.md, Toasts and `Floating`). It is the
`notify` shell message (`be_sdk_api::shell`), told in order with the editor's
other messages; a revision preview may tell it too. Lead with what failed,
"The X could not be Y.", and follow it with the reason as a sentence of its
own (`"The slide could not be duplicated. {failure}"`); a reason that already
says what failed (boat's "Your plan's compute hours are used up for this
month.") can stand alone. One that says the same as another of that
editor's still showing takes its place, so an editor need not throttle its
reports; one that every editor of a block meets each time it opens (lost edits)
is `report_failure_once(what, message)`, said once while the app runs for each
`what`. The editor keeps no
error signal for it, and nothing to dismiss. `editor.offer(message, label,
run)` says something that did not fail, with one button, as the frame's
"Can't undo past here" does: the root answers `surface-event.notice-taken` when
the person takes it. An editor has no toasts of its own in its frame: one whose
dock joins another shows only its tabs and bars, never its main view. A failure that belongs
to a place in the editor (a field that does not parse, a child that could not
open, a list that could not load) is still drawn there. In a test,
`BeuiTest::take_reported_failures()` returns the messages reported since the
last take.

## The graph

The graph (which blocks exist, their names, parents, references and access) is
the host's mirror of the server's. `editor.blocks(query)` is a `Live` of
the `BlockInfo`s for a `BlockQuery` (`Roots`, `Shared`, `Children`,
`References`, `Backrefs`, ...). Nothing lists every block, so a browser walks
a folder at a time from `Roots` and `Shared`.

An editor that shows blocks as nested rows builds them with
`be_sdk_beui::block_tree`: `sections` says which sections there are, and
`BlockTree::walk` walks blocks below them into rows keyed by path, unfolding
what the editor's `open` says, showing what its `shown` filter does, and, while
searching, keeping what `matches` with the blocks above it. Children come from
whatever the editor lists them with: the files pane's live watch per open
folder, or the picker's snapshot of the graph. A block on its own path shows
but never unfolds. A block's menu takes Move, Delete (or Remove link)
and Export as (its own file, a block file, and its editor's exporters) from
`be_sdk_beui::block_menu`, for a `MenuBlock` its place
describes, and renames through `rename_block`, which says why a name is
refused; the files pane, a phone's details and a tab use them. What can never
apply to the block is left out, what can't be done now is disabled and says why
(`MenuBlock::stays`, `kept`). `ask_to_move` asks for the place with a pick
(Picking a block, `Move`).

The editor changes it: create, set parent, name, define metadata.
Each is a `GraphCommand` the host applies to its mirror at once, checks
against the account's access, and hands to its peer. Because the peer is the
host's, a block an instance just created still reaches the server after the
instance closes.

`move_block`, `place_block`, `reorder_block`, `delete_block`, `unlink_block`
and `restore_block` are refused up front, with a notice, unless the account may
edit the blocks they change (the source and destination of a move, the deleted
block a restore puts back), and the block itself when it gets another parent.
Apps are trusted today, so they are not limited to the blocks the asking editor
shows or places: any editor may move or delete any block the account may edit.
Scoping them comes with untrusted apps.

Each answers the id its change goes by, as `editor.set_name` does. An
editor with an undo of its own keeps them and hands them to
`editor.step_changes(changes, undone)`, which takes them back or makes them again,
all or none, and answers how that went (projects/be3/guides/blocks/host.md, "Undo").
What a move, a deletion or a name did is a `be_sdk_beui::moving::Done`: `tell` says it in a toast with
Undo once one of its changes was made (`editor.changes_made`), and nothing of refused ones, and
`tell_alone` is for an editor that keeps no history. `use_gaining` asks how many
people gain access by a move (`editor.count_gaining`), for what asks for it or carries it to say.

## Opening blocks and pages

`editor.open(OpenRequest)` opens a block for the person. With no `page` it is the block's document,
shown where it is open already. With one it is a page: the block in the editor the request names,
which is taken as named whether or not it edits the block's type, and else in the block's own.
`PagePlace::Over` lays it over the page the request was made in, in that one's tab, whose Back shows
that again, or goes back to it if it lies beneath there; from what is in no tab it opens as `Tab`
does, in a tab of its own. That is all an app does to have pages, whatever it is written with, and
one whose shell knows no pages gets a tab. The files' containers and the settings are such pages.
The pages of a tab share the view of its first (`editor.view_state`), so an editor keeps what
differs from page to page under its block (`ViewStateHandle::of`).

## Copying and cutting blocks

A copy of blocks is a reference: `editor.copy_references` writes `be3/blocks` and,
as plain text, each title and its link (with no link base, as on a local
server, the link's `#block/…` fragment alone, which a text reads as naming the
block too); the host adds the blocks' exported
files, read through their types only when a paste asks. Its blocks are the
item's `refs`, which the host translates like any id crossing the protocol.

A cut is recorded by the host, not the clip, and only the host keeps it:
`host().cut_blocks(blocks, holder)`, which it ignores unless `holder` may be
changed; `editor.copy_blocks` forgets every cut, so a cut is a copy followed by
`cut_blocks`. The canvas then removes its references as a delete does; the files
pane leaves a cut link where it is. A paste of `be3/blocks` goes through
`host().paste_blocks(blocks, parent)`, which answers with the blocks the
editor may view (`Pasted`), once the stack has read those nothing shows (one copied on another
device, say) and what they were cut from; the paste fails whole if a block could not be read. The
first paste of each uses up its record, so later ones add references. A block cut from its parent
moves to `parent` (`moved`): the host moves it, unless the editor says it `moves` it itself, as the
files pane does to be able to take it back (`place_block`, projects/be3/guides/blocks/host.md,
"Undo"). `cut_from` names what a block or a link was cut from: of a link, only
while that still lists it, is not deleted and may be changed; the
files pane moves the link out of it (`move_block` with `is_reference`), and
links every block answered without one (`place_block`).
A drag over an editor carries the same clip with a `DropAction`
the host picked from the modifiers (`DropAction::of`): a move, Ctrl or Alt for a
copy (`copy_blocks`), Ctrl+Shift for a reference.

## Picking a block

`editor.pick_block(filter, anchor, picked)` acquires a child without waiting
for one to be dragged in. The SDK places a picker child
(`SubregionContent::Picker`) in an anchored view
(`projects/be3/crates/be-sdk-beui/src/popover.rs`, `ChildPopover`); the host runs it in the
editor that accepts `pick` (`be-app-workspace/src/picker.rs`). A `BlockFilter` says which types
answer and what the pick is for (`PickPurpose`), which decides the panel it opens with:

- `Put`, an editor's own: Search, among the types the editor takes, with those to make as tiles above
  what is there while nothing is typed. What is made lies in the editor's block.
- `New(place)`: New, which makes a block in that place (`Workspace::create_in`). Where the place is a
  block, a row at the end of More kinds links one that is there already. Of one type alone it makes that at once.
- `GoTo`: Search, which answers any block the account may see to go to it, and offers to make one in the
  place given or the folder that lies in (`Workspace::go_to`: Ctrl+K, and Add in a stacked dock's
  switcher).
- `Move(blocks)`: every place one may add to as a tree, where the blocks are now marked, a row that makes
  a folder in the one chosen, and a button that names it, or how many people gain access there
  (`be-app-workspace/src/picker/places.rs`). It answers the place, and whoever asked moves them.

New is a name, the common kinds as tiles (the manifest's `common`), a file to import, and More kinds: every
kind, each before the workspace's templates of it, then under headings of their own the ways a block of one type
begins (a mockup, a vector and a raster drawing are canvases), the games and the kinds to test with, and a field to find one. A kind an update loses has a mark (`LOST`), and no heading. Search
is one field and one list. With nothing typed it lists what was shown lately, or the newest of the types
taken, or of the one picked in the row of kinds; typed, the names and the
names of the folders over them (the `blocks.search` watch, projects/be3/guides/blocks/host.md, Search), then
what says it, then up to three kinds so called and New with the name typed (for a `Put` before the names).
Each panel opened from another is a page over it, which Back leads out of (`Pick::before`). After a touch
or on a phone the view sits on the bottom edge and the picker draws itself as
a sheet, New as high as what it offers. Asked for from a sheet that is closing (a menu's row), that one stands where it is, and
shuts out what it covers, until the picker reports a size, which it does as its own sheet shows; the
picker is told how high it stands (`ChildPlacement::stands`) and goes on from there. A popover is
closed as its page goes out of sight, as when what was picked opens over it on a phone: the page
hears nothing of its children then. The view takes the keyboard as it opens, so typing reaches the
picker at once. `picked` gets the block, or nothing when cancelled; a pick
that failed is reported to the host (Reporting a failure) and `picked` hears
nothing of it either. A new pick replaces the one before. One closed or replaced before the block
it makes is begun makes none. From then on it goes out of sight, holding neither the focus nor
keys, and still answers once the block is there: the picker says so with
`EditorState::handles_dismiss`, and is asked to close instead of being taken away.
Tests:
`BeuiTest::placed_picker()` and `answer_picker(pick)`.

`editor.rename_block(block, anchor)` and `editor.show_host_menu(anchor)` are
the same kind of popup, holding `SubregionContent::Rename` (run in the
workspace's `rename.rs`) or `SubregionContent::Host(HostPanel::Menu)` (drawn
by be-host). An action that opens one gives it `PickAnchor::of_action` (editor.md).

## The command palette

When `open-block.host-palette` is set the host draws the command palette from
the actions every instance describes (projects/be3/guides/apps/editor.md, Actions and the
palette). An editor asks for it with `Editor::open_palette()`
(`shell-message.open-palette`), and it lists the instance's actions and its ancestors'.

## Watches and host calls

A watch of the protocol (a method answering `Watch<T>`, of no arguments) reaches an app as a method of the object it belongs to, which answers a `Live`: `editor.role()`,
`Desktop::of(editor).power()`. It is opened by the first call and answered at once, on every change
and after an app restart. `Desktop`'s are a `Live<Option<T>>`, none until the host answers. Each watch is told of by itself, so one changing wakes no reader of
another. A watch whose opening starts something on the host (`be_sdk_api::starts_anew`, whose
new watches are not told earlier values) is a callback instead, open for as long as its
`Subscription` is held: `Desktop::on_input_captured`, `Desktop::on_pickable_windows`.

The core watches are in `be_sdk_api::account`; some (contacts, program windows)
are answered only to the shell (be-host-grants' `published::shell_only`). The desktop's watches and calls are the `be3:desktop`
extension (projects/be3/guides/desktop.md), usable only by an app whose manifest names it.
A host without an extension answers its watches unsupported, which an editor
sees as never offered.

A call of the desktop's is a method of `Desktop` too: `Desktop::of(host).request_power(action)`.

On the host, `be_host_base::watches::publish::<W>(&value)` sets a value,
`watched::<W>()` says whether any watch is open (the host starts PulseAudio
only then), `openings::<W>()` counts openings and `take_calls(be_sdk_api::requested::power)` takes what instances
asked. `be-sdk-app-host/src/wire.rs` refuses an extension the manifest does
not grant or the platform cannot back (be-host-grants' `published::offered`,
which it passes as `Wire::offering`). Adding one is a
function of its interface (a value to follow is a `fn` answering `Watch<T>`), a `publish` or `take_calls` on the host, and `watch` or `act` in the
editor; nothing else lists them. Tests use `BeuiTest::set_watched::<W>`,
`host_calls` and `take_host_calls`.

A call is gated three times, and is otherwise trusted (all plugins are, for
now): by app, the wire refuses an interface whose extension the app's manifest
does not grant (`Denied`) or the host does not offer (`Unsupported`); by
editor, only the session's shell makes the shell's calls (be-host-grants'
`published::shell_only_call`: the program windows, walling the pointer), and a
preview's editor makes none; and each editor queues at most `MAX_CALLS` of a
method. Nothing gates by which app may call power, Wi-Fi or the rest beyond its
manifest's extensions.

An app the root spawns reaches the extension's watches and calls through a
grant (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): the
root asks `be3:sandbox` for `grant.extension` for each extension its manifest
names (`editor-of`'s `EditorApp::extensions`), and the host serves what the
root grants (be-host-grants' `platform_grant::platform`): the root is what the
host trusts, and it decides each instance's grants from its app's manifest. One
the host offers nothing of is granted as nothing, which the app runs without. Its `PlatformInterface` then answers the instance's published calls
and watch opens at the instance's end of its channel, on its thread: it sets
each open watch from what the host publishes (be-host-base's `watches`, kept
by the thread that publishes it and read through the instance's
`GrantedPart`), and queues each call for the platform's parts
(`watches::call_granted`, at most `MAX_GRANTED_CALLS` of a method), which
`watched`, `openings` and `take_calls` read beside the runtimes'. Neither the
root nor the block stack's instance, whichever serves the editor, sees these
frames. The grant is the instance's, not an editor's: a preview's editor in an
instance granted the extension makes its calls too. The shell's watches and
calls are refused to every instance but the shell's: the root grants the
extension with `ExtensionGrant::shell` to the instance its session's editor
runs in, and changes it while the instance runs (`instance.grant`). The root
grants it only where the session's block opens in one of the editors a session
opens in (be-sdk-root's `session_kind`, `SESSION_EDITORS`), and the host takes
it as granted; an instance that stops being it has what it held of them ended.

The watches the stack publishes itself (be-host-core: contacts, the account's standing,
storage, mutes) are no grant's: whichever process serves the editor answers
them, and reads what the editors it serves for a root watch and call of them
(`served_app::ServedWatching`). What the host says of the device
(`HostDevice`: the platform's preferences and the inspector's, whether it draws
effects, and the push state the handler its platform installs keeps,
`push_device::install`) comes to the root with each frame, which tells the
stack's instance as it changes (`Lifecycle::Device`), and that publishes it to
the editors it serves (`DeviceWatch`).

## Platform services through the root

What an editor asks of its host that only the platform does goes through
`ServingHost`: picking and saving a file, opening a link, copying and pasting,
reporting a failure, reading the app's staged data, turning the device's
notifications on or off. The block stack's instance does none of it itself
(be-host-blocks' `InstanceHost`): a failure it reports is among its notices,
which its root shows, and a paste its root reads for the editor's view as it
does any. The rest it asks its root, which serves it the platform's services on
the instance's own channel (`be3:stack`'s `services`, be-sdk-root's
`Stack::serve`), a call each, answered when done and to that call alone, each
naming the root's instance its editor runs in and the app the stack opened the
editor in, which the root checks that instance runs (`embedded::runs`), refusing
the call otherwise: a link opened as an app's
(`host.open-page`), what it copied put on the clipboard (`host.copy`; an
editor renders every representation as it copies, `Clip::rendered`, and of the copies
editors started only the last reaches the clipboard, `Services::copying`), a file picked or
saved (`host.pick-file`, `host.save-file`; a file picked is stored in the
editor's block as a dropped one is, and answered as be-sdk's `StoredFile`, of
which an editor makes a block of the type that takes it with
`Editor::create_child_of_file`, as an import the stack makes of one does,
`be_host_stack::files::import_stored`), the device's notifications turned
on or off (`set-push-device`; `host.set-push-device`, which the host does with
its platform's handler), a browser asked to keep the device's storage
(`keep-storage`; `host.keep-storage`), and the app's staged data read
(`list-data`, `read-data`, which the root reads among the files shipped with
the host, `host.read-file`). The instance asks it for what an
editor asks directly and for what it needs behind another of its calls (an
export saved, an import picked), each step (`StackEditors::ask_platform`, from
`instance_services::Services`). The host works out the app a dialog is for from
the instance, as it does a published call's (`FileAsk::app`), and refuses one
for an instance it runs no app in; the platforms' dialogs take no title from it
yet, and an answer reaches only the root it was asked for (be-host's
`root::file_dialogs`). Nothing an editor asks piles up: a second pick or save
of an editor is refused as it asks while one waits (`ONE_AT_A_TIME`), a link
takes the place of its last not yet asked, a copy that of every editor's started
before it (`shell-message.copying`, sent as it starts, since one with a
representation still to render arrives later), at most
`MAX_SERVICE_REQUESTS` calls wait on each side (past it the instance's asks
wait in its queue, the oldest dropped, a dialog among them refused, and the root
refuses a call), and a root that stops takes its instance's calls with it. An
editor that closes has what it asked answered as cancelled.

## Offered and permitted

Whether the account has a server to share through is the host's
(`opening.offers-share`, `Editor::offers_share`): false for a local account,
where Share opens a dialog that offers to attach it to one that has
(`Editor::attach_account`, `shell-message.attach-account`) and menus leave out
the access a block is viewed at. Whether this account may
share a given block is its access (it manages the block: the frame's
`can_share`, be-sdk-shell's `Permissions::share`), which only enables or
disables Share. `offers-share` holds for the instance's
life, as the account it opens for does.

## Naming a block's members

An app learns who may view its own block, and what to call them, from a
`blocks.watch` of the `members` subject (`editor.members()`, a
`Ready<Vec<BlockMember>>`): each account that may view the block, and its
author while it may view it too, with a name and `verified`. A contact is
named by the name on its contact card this device verified (`Contact::verified`
set, and no `mismatch` since), the signed-in account by its own (the name this
device holds of it, `be_host_stack::own_name`, which it puts on the card it
hands out), and anyone else by the name its account gave the server, which the
server could change, so `verified` is false and the editor marks it.
`verified` never covers a name the server gave. Nothing else of a
member reaches the app (no email, role or grant; a manager lists those with
`list-access`). It is a block watch, not a published one, because its
answer differs per block and per editor; it is scoped to the editor's own
block so an editor learns only the names of people it already shares a block
with.

The server names them for anyone who may view the block (`Query::Names`,
projects/be3/guides/blocks/server.md); be-host-blocks asks through
`be_host_stack::list_names` once the watch opens (`members.rs`), and again
whenever the block's `changed` moves (a grant, a revoke, a move or a share
above it, any of which can land in the same summary as a new head, so a sent
message asks again too; removing a member from the organization moves the
`changed` of every block they could view, projects/be3/guides/blocks/server.md, "Changes
since"), or after a failed ask (offline) once the graph moves. Each answer is
named afresh from the contacts
(`app_graph::members_of`), so a contact's new card reaches the editor without
asking the server. A host component may not watch it
(`may_be_made_by_a_host`): names are for a person. Tests answer it with
`BeuiTest::set_members`.

## Host components

A host component is a component of the app's wasm with no frame: the manifest
names it under `hosts` (an id; `edits`, the one block type it runs on, one its
own app declares; and `levels`, what the share dialog offers on a block of that
type, Join among them, each with a `name` and a `line` saying what it adds for
the stored block: `HostManifest::levels`, projects/be3/guides/blocks/hosted.md, "The share
dialog"), and the app's `beui_app!` map pairs the name with a root as it does an
editor's; the framework refuses to start unless the roots cover the editors and
hosts together. The root's `BeuiRoot::host(editor)` runs once it is attached,
in a reactive scope kept while it runs, and is where the component does its
work (it needs no `View`, whose default is empty, since it is never shown):
be-app-example-counter's `CounterHost` adds one to its block once the content
arrives, and one each time someone who joined asks (`root/joined.rs`). With no frames, the guest takes in
what changed each time the instance is woken instead (`Toolkit::on_turn`, which
be-sdk-beui runs as `begin_frame` inside that scope, so the effects woken
then run as it ends). The host opens it with `opening-kind.host` (block, type,
whether it may edit) and stops it with
`close`, and it never gets a screen: no frame, no view, no input, so it lays
out and paints nothing. It is attached to its block's replica as an editor is
and calls host services the same way, within a narrower reach, since it runs
unattended with the account's access. The stack's instance enforces it, whatever the
app asks (`Serving::hosting`):
- the graph only at its own block and the blocks below it: every block a
  blocks call names must be one of those, and the call must be one a host may
  make (`blocks::Call::may_be_made_by_a_host`, an exhaustive allowlist):
  writing and replicating content, watching and searching within its reach,
  making blocks under a block, and on a block in reach undo, redo, history,
  unlink, delete, move, reorder, place, restore, define and set-parent to a
  block, and the version commands that stay in its checkout (adopt, resolve,
  finish, update, switch, merge, undo). Opening, sharing or leaving a block,
  closing an editor, artifacts, and a fork, checkout, branch, pull or push
  (which find or place blocks of their own) are not;
- of the host services, only its app's own data (`list-data`, `read-data`);
- no shell message but a failure report, no `open-url`, and no
  gpu. A fetch is the manifest's `network` as for any instance. It is how a
hosted block's host runs (projects/be3/guides/blocks/hosted.md), in be-host or headless in
`be` (projects/be3/guides/apps/runtime.md, "Headless").

The stack's instance has the root run a block's host component while the device hosts the block
(`projects/be3/crates/be-host-blocks/src/hosting.rs`'s `Hosts`): an editor of the block is open
on the device (one that only draws a preview does not count), the account may edit it, and no
other device hosts the block's
session (`be_host_stack::may_host`, from `Seen::session_hosts`, which follows
`session-event.host` and the host each join answers); it stops it otherwise.
Starting it claims the session's lease (`restart_host`), which makes this device
the host, the server's claimed holder; a later claim elsewhere makes that device
the host, and this one stops its component. When the host leaves, no one hosts
until a device with an editor open starts its component and claims. One that
stops while its replica stays open (a preview) has the replica join the session
again (`release_host`, `Replicas::rejoin_block`), which drops the claim; so does
one stopped because another device claimed after it, since its claim stays in the
session and would name this device host again once that device goes. Which claims
those are is be-host-stack's `Hosting::claimed`, each claim since the replica last
joined, and be-host also releases any block the server names this device host of
(`be_host_stack::hosted`) with no component running. That this device hosts comes
only from `session-event.host`, the claimant's own included, never from a claim's
answer, so it stays in order with every other claim; Keep hosting is offered only
where a component runs and the server names this device host. A join of a block's session that
answers no one hosts it while a component runs there (a rejoin that dropped a claim as the
component started again, or a reconnect) claims again (`Hosting::running`). The component hears its block's host channel members as `editor-event.member`
(`member-event`: `joined` with the member's number, account and level, `said`,
`left`), which be-host-stack admits and checks (`projects/be3/crates/be-host-stack/src/hosting.rs`,
projects/be3/guides/blocks/keys.md, "Hosted channels") and the runtime passes on
(`be_host_stack::take_member_events`, read on each pass; the worker queues
them in `Seen::member_news`, which reaches the page on the web too), and
answers one with the block command `tell-member`, which only a
host component of its own block may send. A member goes (`left`) when it
leaves the session, when a message of its does not open (taken then as its new
handshake), when the component falls too far behind to hear it, and when the
signed logs no longer let it in, checked again on `KeysChanged`, `Roots`,
`TreeAdvanced`, a resynchronized connection, and after the device's own change
of the block's access or a ban. A component that starts hears every member
already admitted join. be-host looks again at which components should run only
when a lease (`be_host_stack::lease_revision`), the instances running
(`be_host_blocks::serving::roles_revision`) or the graph changed, and does not start a
failed one again until the block stops being one it should host. Under a root
that reaches the block stack through its instance, the instance runs the same
`Hosts` and asks the root to run each component as a headless editor
(`be3:stack`'s `headless` and `open-headless`), listing the blocks kept in
`core-view.hosting`. A component whose app failed (its open refused, its module
not loaded in time, or a crash) the root lets go of and tells the stack
(`headless-failed`), which marks it failed and stops listing it; the root
spawns it again only once the stack lists it anew. A headless editor's
`headless-role` says what it is: `host{block, host}`, a block's host
component, or `exporter{block}`, the exporter making the dynamic artifact
`block` while an editor watches it (projects/be3/guides/blocks/host.md, "Artifacts"), which
the root opens as an artifact editor and the stack lists until no editor
watches the artifact.

In be-sdk-beui, `Editor::on_member` and
`Editor::tell_member`.

An editor hears whether this device hosts its block as `editor-context.hosting`
(`hosting-here`: `no`, `yes`, `kept`), given by `Hosts` through
`HostRunner::set_hosting`, and be-sdk-beui's frame menu offers Keep
hosting while it is anything but `no` (`Editor::hosting`,
`Editor::keep_hosting`). It sends the block command `keep-hosting`: be-host
then counts the block as edited here once its editors close, so its component
runs on, and the root lists it in its host menu with Stop (be-root's `guest/menu.rs`,
`CoreCommand::StopHosting`), saying whether it hosts the block now or stands by while another
device does (be-wasm-stack-api's `HostedBlock::now`).
While kept, be-host holds the block's replica open itself
(`be_host_stack::open`, let go with `close`), so a lease lost to a disconnect
comes back and the component starts again; only Stop, or the account no
longer allowed to edit, lets it go; meanwhile, without the lease, the device's
replica stays a participant of the session, waiting for it. Only an editor of
the block may ask to keep hosting it. What is kept lives in memory only: quitting be-host stops it.

The other end of the channel is an ordinary editor. An editor opened on a
block whose access is Join opens with `opening-kind.join` (block, type), is
given no content (`Opening::Join`, which shows `BeuiRoot::Join`), and speaks
to whoever hosts the block: it hears `editor-event.channel` (`channel-event`:
`open` with the hosting account, `closed`, `said`) and sends with the block
command `tell-host`, which only a Join editor of its own block may send and
which is lost while the channel is not open. The runtime asks the stack for
the channel while such an editor is open (`be_host_stack::want_channel`), and
the stack joins the block's session as a Join member, handshakes with the
account holding the lease, and makes the channel again whenever the host
changes, the session is joined again, or a message on it does not open
(`projects/be3/crates/be-host-stack/src/joining.rs`); what the editor tells the host leaves
one message at a time, and one the server holds back (`slow-down`) is sent
again, the same bytes, before any after it. An editor open on a block whose
access falls to Join, or rises from it, is closed at the app and opened again
as the other kind, so a participant that falls to Join handshakes as a member.
One that comes while the channel is open hears it open
(`be_host_stack::channel_host`), and the host is asked for the block's state for it:
the component hears `joined` of the member again (projects/be3/guides/blocks/hosted.md).
In be-sdk-beui, `Editor::on_channel` and `Editor::tell_host`.

## Workers

An app's workers (projects/be3/guides/adding_an_app.md, Workers) are not a call
of the editor's: `be_sdk::worker::Worker` calls the sandbox (`be3:sandbox`,
`projects/be3/crates/be-wasm-sandbox-api`), which be-sdk-root grants every app it
embeds (`SandboxGrant::Workers`), as it grants sound, and which is answered at the
app's own end of its connection by `be_wasm_sandbox_host::Server`, never by the
root. An app may also compile a module from bytes and spawn it
(`be_wasm_sandbox_api::guest::sandbox::compile`, then an `instance` of
`source.module`), which talks to it over its channel in whatever protocol the two
agree on. An editor test has no sandbox: `BeuiTest::serve_worker` answers a
worker's calls in the test's own instance.

## Extending the protocol

If an editor needs something the host has, add it to the `be3:app` protocol in
`projects/be3/crates/be-sdk-api/src/lib.rs` (`PROTOCOL.md` beside it describes the interfaces; each is an
`#[interface]` module, whose rules are be-wasm-interface's crate docs, and its types
`be_wasm_schema::Schema` types). An app's request goes in the interface that fits (`host`,
`blocks`, `shell`, `host_services`, `network`); a host request to an app goes in `app`. A new
interface joins `editor_app`'s `Call`, and `./projects/be3/scripts/locks` numbers it in projects/be3/interfaces.lock. Run it after
changing any interface or `Schema` type (`./scripts/verify` does the same): tests check the
lockfiles against the source. When it
concerns one instance and happens once, it is a variant of `editor-event`, which
the editor reads in order from its `editor-events` watch and whose place in
`EditorEvent::queue` says what it replaces while a busy editor has yet to take it
(host: `Serving` makes an `Outbound::Event`, which `Wire::event` puts on the watch;
guest: be-sdk's `Shared::happened`). One that asks the editor to do something is
answered with a call of `shell`, which `Wire` takes only while the editor owes it
(`wire/events.rs`): the editor reads on while it works, a newer
`regenerate-artifact` takes the place of the one before, and only the editor or
its watch ending refuses what was asked. What is so of an editor now, and a later value
replaces, is a field: of `editor-context` where the host says it (`Serving::tell` builds one,
`EditorSession::set_context` hands the editor what differs), of `editor-state` or a view's
`view-state` where the editor does (`EditorSession::said` builds one, sent in the layout commit
when it differs, and its placer reads it in `child-status.state`; be-sdk's `Host::say` changes a
field). What the app
only tells the host is a `shell-message` in one `shell.tell`, not a function of
its own (guest: `Host::tell` queues each in the order the editor made it, and
`EditorSession::outbound` sends the queue). Every function is an `async fn`, or a plain `fn` where
nothing is answered; a followed value is a `Watch`.

- App side: exports are served in `projects/be3/crates/be-sdk/src/wire.rs` as `Delivery`s
  the runtime takes in order; imports are called directly under the editor's
  resource. A value delivered outside a runtime step (a watch's item) has to
  wake the session's waker, or nothing asks for a frame while a driven host's
  clock is stopped.
- Host side: `projects/be3/crates/be-sdk-app-host/src/wire.rs` takes the generated `Call`s;
  a `be3:blocks` call goes on to `be-sdk-app-host/src/blocks.rs`'s dispatcher over
  the host's `BlockStore` (projects/be3/guides/blocks/apps.md, "The graph on the app protocol").
  Answer every call where it is handled; a dropped `Reply` answers
  `Unanswered`. Block ids a call carries go through the checkout's scope
  (`calls::BlockIds`).

Anything both the host and apps draw (labels, painting helpers) goes in
`projects/be3/crates/be-sdk-ui`.
