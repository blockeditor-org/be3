# A smaller app protocol

Depends on: none at the plan level; see each step.

The protocol wasm apps speak (`projects/be3/crates/be-sdk-api`, the `be3:app`, `be3:desktop` and
`be3:debug` interfaces; not be-sdk or beui above it) had grown to 59 traits, 104 async functions and about 320 types
when it was written; 36 of the traits, the watches, are methods since. Most of that is a few ideas each expressed
several ways, not features apps need. Nothing is frozen (projects/be3/guides/frozen_formats.md), so
this plan changes the protocol however it needs to, with no compatibility kept, to make it as small
and as plain as it can be before it is frozen.
projects/be3/decisions/server_protocol_is_five_calls.md did the same for the server protocol.

The protocol stays framework-independent: everything below must be implementable by an app that
is not beui (egui, or a hand-written one), and nothing in it names a beui idea.

The protocol is already Rust `#[interface]` traits (be-sdk-api's `src/lib.rs`, on
be-wasm-interface); what the macro cannot express yet is projects/be3/plans/deferred/interface_parts.md.

Docking across apps (the `Dock*` types, `ChildContent::DockTab`, `ViewPlacement::Dock`) is
projects/be3/plans/a_shared_layout_tree.md, not this plan, but for how its layouts are sent (step 9).

**One at a time.** Every step rewrites be-sdk-api and with it be-sdk-app-host, the root
(be-sdk-root, be-root), be-sdk, be-sdk-beui and the apps. Run the steps one after another, never
in parallel with each other, with projects/be3/plans/a_shared_layout_tree.md's steps, or with
projects/be3/plans/unified_serialization.md step 6. Each step updates projects/be3/guides/apps/ (editor.md,
host_services.md, children.md, runtime.md) for what it changes, and records in projects/be3/decisions/ each
change that replaces a decision there.

## Steps

In the order 1, 3, 5, 7, 6, 9; 10 whenever nobody else changes the root, 11 whenever. Steps 6 and 9 wait for the tabs, so 5 does not wait for them:
what they remove later leaves the grants as 5 sorted them.

### 1. One handle per editor

The handle is the editor's grant, which the app holds
(projects/be3/crates/be-sdk-api/PROTOCOL.md, An editor's content).

Today an editor is named three ways: an explicit `EditorInstanceId` argument (`shell.tell`,
`ScreenRequest.instance`, `ScreenPlacement.instance`, `ChildStatus.instance`), the parent op of a
call (`host_services`, `blocks`), and the exported `Editor` resource.

Change: `Editor::new` is handed a host-side handle for the instance, and every per-editor call,
watch and resource is a method of it or made under it. No per-editor call takes an instance id.
Closing the editor cancels everything made under it, as `host_services` already promises for
its own calls. An editor's content is already served under its grant; what is left is its surface,
which the root serves: the app opens one `surface` resource per editor on its own connection, tells
through it (`shell.tell`) and reads its events from it (`surface_event`).

A frame covers all of an app's editors
(projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, An app has one frame
loop), so the records of one (screens, editors' and views' states) keep a number that says which
editor each is of. No call or resource takes it.

Done when no method or per-editor resource of the protocol takes an `EditorInstanceId`.

### 3. Two flow shapes

A followed value is a `Watch<T>`, a stream with room for one item, whose changes are merged at the
host until the app asks past the last; what must all arrive is a `Stream<T>`
(projects/be3/crates/be-sdk-api/PROTOCOL.md). Each subject is a method that answers one of them. What
is left are the exports the host waits on no answer from, and the records that say one thing
together:

- `run_action` and `node_action` join `input` as one ordered watch, an app's one stream of what the
  person does. Today either overtakes input that waits (be-sdk-app-host's `wire.rs`): the keys typed
  before a command run after it. A test holds the order.
- Everything the host sent before a `draw` can be read by the app within it, held by a test (a draw
  waits while input does: `holds_input`). The dock may then let go of a press handed to one of its
  windows (`State::take_handed`, beui-dock-host) at the end of the frame it came in, taken or not:
  today the press may come a frame after the ask it is for, so one that something else took leaves
  the next press on that window moving it.
- `surface_event` becomes the stream of the `surface` resource. Depends on: step 1.
- What the same side serves of one subject becomes one record: the preferences and the UTC offset
  (the root, on the app's connection); the account's role and the link base (the block stack, under
  the editor's grant); the settings app's push device and preference sources. The storage usage stays
  its own watch, as the host asks the server for it only while it is watched, and so do contacts and
  mutes, which change apart. Whether the window is laid out for a phone is a call the shell makes
  (`set_phone_layout`), not a watch.

`screens` and `configure` go with step 7, which must cover the screens said without a draw
(be-sdk-root's `embedded.rs` says an empty list).

An app export is then only a call the host waits on an answer from (`draw`, `shutdown`,
`paintings`).

Done when no export answers nothing but `screens` and `configure`.

### 5. A core every app gets, and grants for the rest

It removes few lines; what it is for is that an ordinary app sees about half of the protocol.

`editor_app::Call` dispatches every interface to every app except `be3:desktop`, which is
already a grant an app's manifest names (be-sdk-manifest's `extensions`). `be3:debug` and parts
of `host_services` (`set_phone_layout`, `set_push_device`, `list_data`, `read_data`,
`terminal_host_*`, agents' tokens, ownership transfer) serve only the shell, the desktop app or
debugging tools.

Change: the core is what an ordinary editor needs (a checklist, a canvas, a browser). Everything
else is a grant, as projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md defines one:
an interface an app's manifest asks for and its spawner hands it, refused otherwise. An instance
holds the union of the grants of the editors it has open, which the root keeps current as
editors open and close; each way of opening an editor brings its own set. The editor itself is
a grant (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, The editor as a
grant), which this step follows rather than decides.

This step owns the design of what each kind of guest imports and exports: the core, and each
grant as one named package. That is what projects/be3/plans/unified_serialization.md calls worlds, and the
`#[interface]` macro learns to name a world (a set of interfaces a kind of guest imports and
exports) here, as this step needs it.

The grants, by who uses them today:

- `shell` (the workspace, the desktop): show requests, sharing, ownership, contacts, mutes, the
  phone layout. It replaces the `ExtensionGrant::shell` flag.
- `account` (the settings): storage, the push device, preference sources. `list_access` and
  `set_access`, which the shell uses too, stay in the core.
- `agents` (boat): block agents, their tokens, the terminal host's binary.
- `desktop`, as now.
- `debug`, as now, with `list_data` and `read_data`, whose one user (the deterministic game) earns no
  grant of its own.

Showing anything outside the rectangle the app was placed in (anchored views and windows) is no
grant while every app would hold it (projects/be3/decisions/plugins_are_trusted_for_now.md): one
that all hold checks nothing. An app confined to its rectangle is
projects/be3/plans/deferred/confined_app_layout.md. What keeps that possible is already in the protocol: a
view's `AnchorSpace.bounds`, which be-sdk-root hands each child as its placer's
(`children.rs`'s `placed_space`, `floating.rs`), is where its anchored views may go.

Within the core, block operations are grouped by what they act on (a block, files, the
clipboard), three interfaces, not spread over `blocks.act` (`BlockCommand`, 20 variants), about 30
`host_services` functions and `ShellMessage`. The version control commands go apart from the rest of
`BlockCommand`. `make_contact_link` and `list_share_links` go if no app calls them.

Done when an app that names no grant can reach only the core, and each grant is one interface
(or one package of them) with its own name.

### 6. One form for each dialog and each close

The root already places the host's dialogs as children (be-sdk-root's `children.rs`:
`ChildContent::Picker`, `Rename`, `Export`, `Creation`, `ArtifactSettings`). What is left are the
duplicates around them:

- `ChildContent` mirrors `OpeningKind` (creation, artifact settings, picker, rename, export and
  host each appear in both): `ChildContent` becomes an `OpeningKind`, or one of what is not an
  editor (a program window, a dock tab's body).
- Export has five forms (`BlockCommand::Export`, `ShellDialog::Export`, `ChildContent::Export`,
  `OpeningKind::Export`, `host_services::export_block`), and share and close more than one each
  (`ShellDialog`, `DialogRequest`): each dialog is asked for one way, as a child, except share, a
  show request, as the shell draws that dialog. A block's file is exported by reading it and saving
  it (`save_file`).
- Closing has about seven forms (`BlockCommand::CloseEditor`, `ShellDialog::Close`,
  `ShellMessage::CloseDialog`, `CloseChild`, `LeaveFrame`, `ViewStopped`, dropping the
  `Editor`): closing is the placer dropping the child, or the editor asking its placer to drop
  it with one message; a dialog answers through the child's status (`child-status.answer`). The
  placer may also ask the child to close (one message, for `DismissChild` and `CloseChild`), which
  is answered: closed, or kept open and why, as closing the desktop waits on it. `ViewStopped`
  becomes part of the view's state. `LeaveFrame` stays: it gives back the placer's frame and closes
  nothing.

Done when each dialog and each way of closing has exactly one form in the protocol.

### 7. The frame cycle

- `screens` and `configure(serial)` always go together: both become part of `draw`'s request.
- `host.layout(ScreenLayout)` and `laid_out(LayoutCommit)` both tell the host about the same
  screens: the surface each screen is drawn into becomes part of the layout commit.
- `ScreenRequest` carries flags that restate `ViewPlacement` (`docked`, `windows`,
  `host_place`, `anchor_space`, `origin`): each placement variant carries its own data.
- `FrameReport` has seven lists of rectangles (`painted`, `floating`, `floating_painted`,
  `marks`, `marks_painted`, `drawing`, `claims`): they become one list of typed
  regions, each a rectangle and what it is. Overlays drawn inside a view stay in it, since an
  anchored view for each would cost a surface.

Done when a frame is one call from the host, a layout commit and a present commit, and each fact
about a screen is said once.

### 9. Layouts sent by what changed

Three things that cross the protocol go whole when any part of them changes, and be-sdk finds
that they did by comparing them with the last (be-sdk's `docks.rs`, `sent`; be-sdk-root's
`embedded.rs`, `ask_kept`), which be3's design principles rule out:

- What an app declares of its dock (`DockDeclaration`): every pane, tab, bar and title of the view
  but the pictures it sent before, for a tab renamed. The declaring dock (beui-dock's `docking.rs`)
  knows each node that changed by its key.
- What the host answers of it (`DockHosted`): the layout, and the lists of tabs open, visible and
  covered. A divider dragged sends all of it to each editor joined, once a frame.
- What an app is asked for (its `ScreenRequest`s): every screen for one that moved or was
  resized. As a window is moved or resized the root holds the places back
  (`Embedding::place_carried`), a workaround that goes once a place is sent alone.

Change: each is a stream of changes by identity, the first of them the whole: a tab, pane or
split by its path, a screen by its id, a body's cover by its tab. The sender names what changed from
the signal or the edit that changed it. Do it after steps 3 and 7, which settle what a stream is and
where a frame's screens are said.

Done when renaming a tab, dragging a divider and moving one screen each send one record, held by
tests that count them, and nothing compares a declaration, a hosted dock or a list of screens.

### 10. The root's own watches

`be3:root` (be-wasm-root-api) asks for what it follows with calls that name the generation they saw
(`seen: u64`, `#[standing]`: `core`, `notices`, `displays`, `lock`, `statistics` and others). Each
becomes a `Watch<T>`, and the generations go on both sides.

Done when no method takes a generation.

### 11. The type modules' clock

A type module's clock (`Stream<u64>`, be-sdk-type-api) is a second kind of latest value, for whose
sake be-wasm-ops' `Outlets` know `Backlog::Latest`. It becomes a `Watch<u64>`, and `Backlog` goes: an
outlet then queues up to its limit.

### 8. Close the plan

A decision record replaces this plan, with the protocol's interfaces, resources, methods and
types counted again against the figures at the top of this file.
