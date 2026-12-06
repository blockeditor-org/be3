# A smaller app protocol

Depends on: none.

The protocol wasm apps speak (`crates/be-sdk-api`, the `be3:app`, `be3:desktop` and `be3:debug`
interfaces; not be-sdk or beui above it) has grown to 22 interfaces, 45 resources (38 of them a
`…Watch`), 113 async methods and about 317 types. Most of that is a few ideas each expressed
several ways, not features apps need. Nothing is frozen (guides/frozen_formats.md), so this plan
changes the protocol however it needs to, with no compatibility kept, to make it as small and as
plain as it can be before it is frozen. decisions/server_protocol_is_five_calls.md did the same
for the server protocol.

The protocol stays framework-independent: everything below must be implementable by an app that
is not beui (egui, or a hand-written one), and nothing in it names a beui idea.

plans/unified_serialization.md (step 5, the protocols as `#[interface]` traits) and
plans/host_as_platform_adapter.md (grants, `be3:root`) change the same code; whichever lands
second adapts to the other.

Docking across apps (the `Dock*` types, `ChildContent::DockTab`, `ViewPlacement::Dock`) is
plans/a_shared_layout_tree.md, not this plan.

## 1. One handle per editor

Today an editor is named three ways: an explicit `EditorInstanceId` argument (`shell.tell`,
`AudioStatusWatch::new`, `WebView::new`, `ChildStatusesWatch::new`, `DockWatch::new`,
`ScreenRequest.instance`, `ScreenPlacement.instance`, `ChildStatus.instance`), the parent op of a
call (`host_services`, `blocks`), and the exported `Editor` resource.

Change: `Editor::new` is handed a host-side handle for the instance, and every per-editor call,
watch and resource is a method of it or made under it. No per-editor call takes an instance id.
Closing the editor cancels everything made under it, as `host_services` already promises for
its own calls.

Done when no method or per-editor resource of the protocol takes an `EditorInstanceId`.

## 2. State is state, events are events

Much of the protocol sends state as messages:

- Editor to host: `ShellMessage`'s `Menu`, `IntrinsicSize`, `DragAccepted`, `Focused`,
  `HandlesDismiss`, `ShowCard`, `Present`, `ArtifactDescribed` and `ArtifactFailed` each replace
  the last one sent.
- Host to placer: `ChildStatus` (26 fields) mostly hands those same values back up (`menu`,
  `intrinsic`, `card`, `picked`, `dialog`, `error`, `fullscreen`, `menu_asked`, ...).
- Host to editor: `EditorEvent`'s `SetEditable`, `PresentingChanged`, `Presence`, `FocusChanged`,
  `Resized` and `Hosting` are state.

Change:

- An editor publishes one `EditorState` record per instance (with a per-view part where a value
  belongs to a view) in its layout commit, whole or as the fields that changed.
- A placer reads a child's status as that same record plus what only the host knows
  (`available`, `active`, `raised` and the like): one type, not a message type and a status type
  that mirror each other.
- The host gives the editor one `EditorContext` value (editable, presenting, presence, focus,
  hosting), watched as a whole.
- What remains of `ShellMessage` and `EditorEvent` are events that happen once: copy, paste, a
  drag starting, a pick, a close, a failure to report, a dismissal.

Done when no message variant of either direction exists only to replace the value its last
instance carried.

## 3. Two flow shapes

All 38 watches have the shape `new()` + `next()`, but `next()` means three things: the latest
value (preferences, the UTC offset, the account's role), changes merged since the last answer
(fonts, child statuses, dock updates), or queued events (`Input`, `WebView::next_events`,
`ShowRequests`). And what the host pushes arrives two ways: some as app exports (`screens`,
`configure`, `describe`, `run_action`, `node_action`, `Editor::hear`), some as watches the app
pulls (input, preferences).

Change:

- Two generic shapes replace the hand-written watch resources: `Watch<T>`, the latest value,
  and `Stream<T>`, events in order (be-wasm-ops already has streams). Each subject is a method
  returning one of them, not a resource type of its own.
- An app export is only a call the host waits on an answer from (`draw`, `shutdown`,
  `commit_creation`, `render_clip`, `paintings`). Everything else the host sends is on a watch
  or a stream the app reads.
- Small watches of one subject merge into one record: the account (role, storage usage, push
  device, mutes, preference sources, contacts), the host's environment (preferences, UTC
  offset, the link base, the phone layout). Fonts stay their own stream: they carry face data
  and change rarely.

Done when the protocol defines no `…Watch` resource and no export that answers nothing.

## 4. One vocabulary for actions

`MenuCommand` and `DescribedAction` are the same thing (id, label, glyph, shortcut, enabled,
checked); menus have two shapes, a tree (`MenuEntry`, `MenuSubmenu`) and a flat list with
depths (`MenuItem`); and an action is invoked five ways (`MenuChoice`, `ChildMenuPick`,
`run_action`, `node_action`, menu asks).

Change: a view publishes its actions (`Action`: id, label, icon, shortcut, enabled, checked).
A menu is one tree shape that names action ids, with separators and headings; where a menu shows
an action outside itself (`MenuPin`) is part of the menu, not of the action. The menu, the command
palette, shortcuts and assistive technology all invoke an action with one call naming the view
and the id. Assistive technology's own node actions (focus, scroll, set value) stay as they are:
they act on a node of the description, not on a command.

Done when one type describes a command and one call runs it.

## 5. A child is an opening

`ChildContent` (11 variants) and `OpeningKind` (8) mirror each other: creation, artifact
settings, picker, rename, export and host each appear in both. Export alone has five forms
(`BlockCommand::Export`, `ShellDialog::Export`, `ChildContent::Export`, `OpeningKind::Export`,
`host_services::export_block`), and closing about seven (`BlockCommand::CloseEditor`,
`ShellDialog::Close`, `ShellMessage::CloseDialog`, `CloseChild`, `LeaveFrame`, `ViewStopped`,
dropping the `Editor`).

Change: a child places an opening: `ChildContent` is an `OpeningKind`, or one of what is not an
editor (a web view, a program window, a dock tab's body). Every dialog
of the host's (share, export, rename, pick, create) is a child opened as that kind, placed where
the editor wants it, so there is one way to ask for each. Closing is the placer dropping the
child, or the editor asking its placer to drop it with one message; the host's own dialogs
answer through the child's state (section 2).

Done when each dialog and each way of closing has exactly one form in the protocol.

## 6. A core every app gets, and grants for the rest

`editor_app::Call` dispatches every interface to every app. The 13 `be3:desktop` interfaces,
`be3:debug`, and parts of `host_services` (`set_phone_layout`, `set_push_device`, `list_data`,
`read_data`, `terminal_host_*`, agents' tokens, ownership transfer) serve only the shell, the
desktop app or debugging tools.

Change: the core is what an ordinary editor needs (a checklist, a canvas, a browser). Everything
else is a grant (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md) that an app's
manifest asks for and its spawner hands it, refused otherwise.

Showing anything outside the rectangle the app was placed in is one of these grants: making
anchored views (context menus, popups, tooltips, sheets) and opening windows. An app without it
cannot make either itself: the host refuses the screen it opens for an anchored view and its
window requests. It is spawned under a layout service of its own instead
(plans/a_shared_layout_tree.md, The layout service), which holds no such grant either and
draws the app's popups and windows inside the app's rectangle, so the app is confined by what
serves it rather than by the host clipping it. The confined bounds `AnchorSpace.bounds` describes
("the app's own box for a confined one", `bounds_within` in
`crates/be-host/src/compositor/anchored.rs`, which nothing calls confined) then has no use and
goes: whatever makes an anchored view may escape its rectangle.

Within the core, block operations are grouped by what they act on (a block, files, the
clipboard), not spread over `blocks.act` (`BlockCommand`, 20 variants), about 30 `host_services`
functions and `ShellMessage`.

Done when an app that names no grant can reach only the core, and each grant is one interface
(or one package of them) with its own name.

## 7. The frame cycle

- `screens` and `configure(serial)` always go together: one call.
- `host.layout(ScreenLayout)` and `laid_out(LayoutCommit)` both tell the host about the same
  screens: the surface each screen is drawn into becomes part of the layout commit.
- `ScreenRequest` carries flags that restate `ViewPlacement` (`docked`, `windows`,
  `host_place`, `anchor_space`, `origin`): each placement variant carries its own data.
- `FrameReport` has eight lists of rectangles (`painted`, `floating`, `floating_painted`,
  `marks`, `marks_painted`, `scrims`, `drawing`, `claims`). Either they become one list of
  typed regions, or overlays drawn inside a view become anchored views, as
  decisions/anchored_views_for_everything_that_escapes_a_frame.md did for popups, and most of
  the lists go. Measure what the extra surfaces cost before choosing the second.

Done when a frame is one call from the host, a layout commit and a present commit, and each fact
about a screen is said once.

## When this is done

- guides/apps/ (editor.md, host_services.md, children.md, runtime.md) describe the new protocol, and decisions/
  records each change that replaces a decision there.
- Every app in `crates/be-app-*`, be-sdk, be-sdk-beui and the hosts (be-sdk-app-host, be-host,
  the root) speak only the new protocol, with nothing kept for the old.
- A decision record replaces this plan, with the protocol's interfaces, resources, methods and
  types counted again against the figures at the top of this file.
