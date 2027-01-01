# Organizations, workspaces, sessions and view state

Part of the block stack (projects/be3/guides/the_new_block_stack.md). How the host lays an
organization out in blocks. Block, workspace and organization settings,
resolution and settings access are projects/be3/guides/settings.md; this file covers
device profiles, the settings for the device itself, sessions and view
state.

## Organizations and workspaces

A device's accounts live with the block stack that runs them: natively under a root, the stack's
instance keeps them in the directory be-host granted it (`granted/stack/accounts.sqlite3` in
be-host's data directory), and be-host keeps none; the page keeps them in
be-host's own `accounts.sqlite3` (projects/be3/guides/apps/runtime.md).

The account switcher picks an account, the Organizations screen one of its
organizations (opening the only one by itself), and everything below happens
inside that one. A workspace is any root block (`BlockParent::Root`) that is
not a system block (`be_sdk_beui::sections::is_workspace`); its name is its
`NAME` and its members are its grants. New ones are of
`be_block::WORKSPACE_TYPE` (a folder-shaped `workspace_ui_types::Workspace`).
Only workspaces and an account's own `Settings` are put at the root, though
the server accepts any block there, so an old one left at the root shows as a
workspace. Opening an organization ensures the account's "My files"
(`RootSettings::ensure_my_files`, the `MY_FILES` key) and its Unfiled
(`ensure_unfiled`): another derived root, `be_block::unfiled(organization,
account)` of `UNFILED_TYPE`, reserved for that account by the server as My
files is, and seen by an administrator as My files is. Unfiled has no content;
it holds every block whose parent names it (projects/be3/guides/blocks/server.md,
Liveness), so making a block there edits nothing anyone else must be able to
edit.

Home, the files' first page (`HomePage`, `projects/be3/crates/be-app-file-tree`), is the sidebar where the dock is
wide or medium and a page of its own where it is narrow: a button that opens the search (Ctrl+K's picker,
`PickPurpose::GoTo`), Recent, Pinned (the pins of every workspace, once each) and Places: a row per
visible workspace (My files first, never another account's), New workspace, Unfiled, Shared with me
(`BlockQuery::Shared`) and Recently Deleted, which are listed when empty too. The sidebar has them as
a tree, whose rows that hold others have a plus; "Show only this in sidebar" in a folder's menu makes that
folder its root, for that window. A narrow Home has them as rows with their counts, and Recent as
cards. To a guest (`Editor::role`) Places is Shared with me alone, holding everything the guest
reaches there, and nothing offers New: a guest makes
nothing in the organization but its own settings (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
System, the account's own `SYSTEM_TYPES` roots, is a page the host menu opens. The account's button on Home
opens that menu, and has a dot while something waits to be sent or the device is offline
(`StandingWatch`).

A row whose block has
something unread (`BlockInfo::unread`, a chat's new messages) carries its count
as a badge at its end, as a messaging app's conversation list does.

A document that is open anywhere is shown where it is. One opened in what a tab shows (a link, a card
on a canvas) opens in that tab, after it: the request says which of the shell's children it was made in
(be-sdk-api's `OpenRequest::from`), and the shell knows that one's tab (`TabItem::opens_in`). One
opened from the files or with Ctrl+K is a tab of its own, and one that Add in a phone's switcher picks
opens in the tab shown (`Workspace::go_to`).

A folder or a workspace block is only a container: it has no editor (its type's `press` is
`Zoom`, be-sdk-manifest's `BlockTypeDocument`). What shows it is a page: the block in the files'
editor (`OpenRequest::page`; projects/be3/guides/apps/host_services.md, Pages), its children under
its name, over the page it was opened from in the same tab, or with a middle click, Ctrl+Enter or
Open in new tab in a tab of its own. Any block with children has such a page, from its row's menu.
Opened anywhere without an editor asked for (Ctrl+K, a card, a link, a picker's answer), the
workspace shell lays the container's page over what the tab of My files shows (`MY_FILES_TAB`). That
tab is always there, as the files are: they are its first page (projects/be3/guides/beui/docking.md),
so a wide dock has them beside the tabs, a narrower one behind a button, and a phone beneath the
folders gone into, with My files left out unless somebody opened it (`Workspace::open_place`).
`Workspace::set_files` names the files' tab and editor. A page is not the focused block: that stays the document shown last. The
pages of a tab share its view, where how each container is arranged is kept, and the host's undo
goes by the view, so Undo takes back what was done in a folder since left. Only an editor asked for
by id (the debug editor, `be-app-example-block-debug`, from Open with) shows a container as a
document. The picker makes a folder itself, empty, where an import would land (`made_here`), so
making one opens nothing and the files name it in place. The files are also how a person fills one:
its rows, and blocks carried in from a tab, a card or another page of the files, drop into a
folder's row, among the rows of one and on the page itself (carried in, moved, or linked with the
link modifier, or copied; beneath what is carried it says where it goes and how many people gain
access), and a row's menu renames it in place, or on a narrow dock in a panel. A tab's title is
renamed in place too, by a double click or F2 (`BlockTab`, be-sdk-shell). A row dropped at a
pane's edge or in a row of tabs opens there, a container as its page.

Unfiled, Shared with me and Recently Deleted (`be_block::FilesSection`) open as such pages too, from
their rows on Home, whose chevrons fold them in the sidebar.
The page of each is a block the account has one of in an organization, with an id derived from both, so
that two devices of an account make the same one. A local account's stay behind with its settings as it is
attached to one on a server, which has its own. Unfiled is
its own, and the others are views of the files' editor in the account's settings, listed in
`Settings::pages`. The host makes them without the network (`RootSettings::ensure_pages`; for a guest,
Shared with me alone), lists them nowhere, and lets no app change, move, share or delete one
(`be_host_stack::access`). An app that is given the id tells the section from it
(`files_section`, be-sdk-beui). Unfiled's page takes what is made and dropped there
(`be_host_stack::may_fill`), the others' nothing.

What the files do to a block is in one menu (`root/menu.rs`), the same from a row, a tile and a
right click: Rename, Move and Share, then what is for it now, More with the rest, and Delete. Its
page's More (`container_menu` in `root/bar.rs`) and a phone's File details (be-app-workspace's
`phone.rs`) have its head and Delete, but not yet what it has under More
(projects/be3/plans/files_pages.md). What each offers of a block, and why not now, is said once, by
`MenuBlock`, `movable` and `deletable` (be-sdk-beui's `block_menu.rs`): a workspace has no Move and
My files no Delete. What was
moved, deleted or renamed is told with Undo beside it, which goes through the view's history
(`root/history.rs`); the name a new block is given at once is not told.

A container's page (`root/page.rs`) has the folders above it, from their parents, so they follow a move
(`folders_above`), then its name with what is done in it as a whole: the order, rows or tiles, More and
New. On a narrow dock New and Search float at the bottom (`PageFoot`), and the page ends above them.
What it holds is one flat list: only the sidebar is a tree. A row and a tile (`root/icons.rs`) show the
block's picture, else its thumbhash, else its icon, and a folder the icons of its first children. Rows
are compact or comfortable and pictures small or large, rows by the main pointer until one is picked.
The order is the block's own (the default, the only one rows are dragged among) or a sort by name, kind,
newest or size, which leaves the stored order alone; what is dropped on the page then goes into the
container. Each container's choice is the files' view state
(projects/be3/decisions/file_tree_arrangements_live_in_the_view.md). While it loads, where it could not,
where there is no access and where it is empty the page says so in place of its rows; an empty one offers
the kinds of New as tiles to whoever may add. Beside its name a row says at most two things of its block,
the most pressing (`root/marks.rs`): the rest is in Inspect.

A picker places a new block where it is asked. A block made without a place
the person chose goes to Unfiled: a pick with no place (whether it makes the
block, imports a file or copies a template: `Pick::import_parent` falls back
to `created_parent`), an editor with no block of its own, "New file here"
beside a block nothing holds, a new database view beside one in no folder. `be` imports and `be sync` always name their place. So
My files holds only what the person put there. Apps name it
`block-location::unfiled` and list it with `block-query::unfiled`; the host
resolves it to the account's own and reads a block in it back as `unfiled`.
Until the graph has it (it waits for the organization's blocks, so offline on a
first run it never comes) the host refuses a call naming it, and a creation
committed there fails with "Your files are still loading". Moving a block out files it; moving between workspaces is the host's
`move_block`.

Unfiled in the files pane is a flat list, newest made first (block ids are
UUIDv7, the host's imports included), each row saying which app made the block
(`CREATED_BY`, the app's manifest id, which the host sets on every block an
app creates, imports or copies and strips from what an app sends) and where it
is used, from its backrefs other than views (an open tab) and system blocks,
or "Not used anywhere". Its
menu offers "Move unused to Recently Deleted"; nothing is deleted
automatically. Deleting from Unfiled detaches the block with `DELETED_FROM`
naming Unfiled, and Restore puts it back; a restored block whose place is gone
goes to Unfiled.

## The account's Settings block and device profiles

Each account keeps what is its own in an organization under one top-level
`Settings` block it authored, found by author (an administrator sees every
account's). When two devices each made one before seeing the other's, both are
read as one (`Settings::merged`, lowest id winning a clash) and written through
the lowest. One that does not open (`root_settings::Unopened`) leaves the others
to be read. While one may still open later (`root_settings::awaited`), nothing it
may name is made anew: no settings, profile, session or block of a settings
kind. The screen says why it waits, and an app's control whose kind has no block
yet says why it changes nothing (`Unwritten::Unopened`). New settings are made
once none is left but those gone for good, and a
new session or profile once the one the settings name is known to be no block.
(A listing the server fails to answer is no empty one:
projects/be3/guides/blocks/host.md, "Readiness".) The settings editor shows
someone else's `Settings` or profile with a notice and changes nothing.

A settings profile is a `SettingsProfile` child of `Settings` (listed in its
`profiles`) with `kinds` of its own and a `class` (`DeviceClass`: Desktop,
Phone, Tablet, E-paper tablet). Each device uses one (`device_profiles`, keyed
by client id); whoever runs the block stack (be-host's frame, or the stack's
instance) makes one named after the class the first time a device opens the
organization (be-host-core's `StackState::ensure_session`). be-host's
`device_class` picks E-paper tablet when the session found an e-paper panel,
Phone on Android, Desktop otherwise, and hands the stack's instance its class as
`start`'s `device`; Tablet is only picked by hand.

A class's defaults are listed per settings type in one place
(`DeviceClass::display_defaults`, `display_edits` when the class changes).
`ensure_profile` writes them into the profile's own blocks, and when there are
any the host opens the profile's page (`SettingsProfileView`,
`be-app-settings` `root/setup.rs`), which shows "Set up this device" while the
profile is this device's and still keeps defaults that differ from every
device's value. Nothing is stored to say a profile was set up.

## Writing a layered setting

A change syncs by default: it goes to the every-device block. A setting is kept
on this device exactly when this device's profile block sets it; nothing else
records that. A screen known only by its connector (no EDID serial) is always
this device's alone. Each field is described once as a `be_block_content::Setting`
(`DisplaySettings::theme_setting()`, `mode_setting(id)`), and
`Setting::layer` is the one rule for which layer a write goes to; every write
goes through it (`be_sdk_beui::LayeredSettings` in apps, be-host-core's
`device_settings`). `LayeredSettingsRow` gives every row Keep on this device
and Reset to default (`<id>.keep`, `<id>.reset`); `ChangesToast` names what
now applies on every device with Keep on this device only and Undo.

The settings app's pages use beui's `Page`, `Section` (`grouped`),
`SettingsRow` and `ActionRow` in a `GroupedRow`, and show a section only where the host
offers the matching host value (`Displays`, `Power`, `InputDevices`; only a
login session publishes `Power` and `InputDevices`). Compare devices
(`root/devices.rs`) tables what each profile keeps.

## Settings for the device itself

Display and input settings set the device up, so what they say reaches the platform. No host
layers them or knows their blocks:

- **The stack's instance** resolves them. be-host-core's `HeldSettings<R>`
  (`held_settings.rs`) holds a kind's layer blocks, layers them and keeps the outbox of
  writes not yet written, holding the blocks its own `RootSettings` names for this device
  (`Core::settings_layers`); a kind no block holds is the defaults. `device_settings.rs`
  turns the layered values into what the device is to do: be-lib-ui-types' `DisplayConfig`
  (per display its mode, rotation, scale, position and use, and the main one) and
  `InputConfig` (key repeat, pointing devices, remaps), which know nothing of blocks, and
  `SessionSettings` (the person's preferences, how large the windows and the on-screen
  keyboard are drawn, and when the displays turn off and the session locks). `be3:stack`'s `device-settings` answers them.
- **The root** (be-sdk-root's `settings::relay`) sends the first two to its host
  (`be3:root`'s `configure-displays`, `configure-input`), typed as they are, and does the rest itself: its
  preferences are the person's over the system's (`settings::preferences`; an unset one
  follows the system, projects/be3/guides/beui/components.md, "Preferences"), and it waits
  for the session to be idle (`host.idle`) to turn the displays off (`host.displays-off`)
  and lock. It asks for the scale and the keyboard's height with `host.scale-windows`, which
  the host sets as its displays' or its window's zoom and its on-screen keyboard's share. It has the host
  keep `SessionSettings` on the device as bytes the host does not read (`host.keep`,
  `host.kept`), and with none kept and no stack goes by its `Default`, which is what
  settings that say nothing resolve to.
- **The host** hands the configuration to the platform
  (`beui_platform_drm::DisplayControl`, `InputControl`, nested Wayland clients), answers
  whether it can, and keeps the last of each in `host_state` (`Kept`), to set the device up
  before the root runs or anyone signs in; the blocks stay the source of truth. What changes
  on the device itself it hands back in the same types (`host.display-changes`), and the root
  has the stack write them (`change-displays`).

`DisplaySettings` keeps a screen's mode, rotation, scale and use in a map apiece, keyed by EDID
make, model and serial or by connector, so writing one never puts back another, as a map entry
is written whole; they are read together as `DisplaySettings::screen`. Every setting is an
`Option`; unset means the default libinput or the monitor reports, read by editors as the
`InputDevices` and `Displays` host values. Settings, configuration and host values share types
from `be-lib-ui-types` and `be-lib-ui-preferences`, so nothing converts between them.

A changed display setting is not kept on the device until someone keeps it. A mode change that
moves what a monitor shows (a rotation is kept at once), or a monitor at a mode this device
never kept, has the root ask "Keep these display settings?" (`host.displays`, from be-host's
`display::guard`). Each change is a round (`Guard::prompt`) with its own countdown; Revert,
Escape or 15 s of frame clock put back the earlier modes, which the host says as a
`DisplayChange`: what the setup was, what it is, and whether the device fell back to it. A mode
nobody answered for (`Guard::expire`) falls back on this device alone, since someone may have
chosen it on another where it shows, so it is written to this device's layer, whose block is
made for it where the profile names none (`Core::make_display_layer`). What a device kept is not
asked about at its next start (`Guard::boot`). The
stack writes only the difference, by the layer rule, to each layer's own content, so a screen's
maps never pick up a rotation they only inherit (`device_settings::change_displays`), and as a
`LayerWrite`: the content it lands on and the content wanted, whose difference is carried into
whatever the layer holds when it is applied or sent (`Document::merged_toward`), so a setting
written there meanwhile stays. The modes each monitor showed once answered are device memory
(`host_state`'s `tried_display_modes`), not a setting.

## Sessions

A session is what a person has open, separate from the settings, so a new one
keeps them. It is a view block of a shell editor: workspace-ui
(`WORKSPACE_EDITOR`) or the desktop app (`DESKTOP_EDITOR`, for
`be-host --desktop`). `Settings::sessions` lists them, and
`Settings::session(shell, client)` is the one this client uses for a shell, so
the desktop and the workspace shell keep their own. The host opens the shell
on it (creating one named after the device when missing) and reopens the
shell when it changes; its sessions screen picks profile and session.

A shell keeps its dock layout and the tabs it showed last in the session's view
state. Every tab, and the file tree, is a view block child of the session that
the layout references. A tab on a block that is itself a view block uses it as
its view.

The tabs shown last are the `Recent` view state (be-sdk-beui's `recent.rs`), 50
at most: the open ones, then the closed, each from the one shown last, with its
documents, their views and how they lay in the tab (`DockingSnapshot::parts`).
The shell writes it with its layout, and a closed tab is what was written of it
while it was open, so nothing is saved as it closes. A view is in one tab at
most: opening a document of a closed tab, in the editor its view was of
(`SavedDocument::drawn_by`), takes its view out of there, so what the editor
kept (the text app's scroll position and caret) survives going back on a phone
or a restart. The views of a tab pushed off the end are detached.

Home lists them first, reading the
view state of the block its own view is in: on a narrow dock the last two of all of them, and
beside the tabs 5 of the closed ones, since the tab bar there shows the others
and the files then stay still as tabs are opened and switched between. "See all" opens the
switcher (`Editor::show_tabs`). While a
pointer is over the files the list waits, so no row moves from under it.
They ask for one as
`open_block_via(view, VIEW_TYPE, session)`, and the shell shows it or puts it
back as it was (`DockingLayout::put_back`). A phone's switcher lists the closed
ones (`DockClosedTab`), and Ctrl+Shift+T opens the one closed last
(`Workspace::reopen_closed`). Both list, and the shell opens, a closed tab without
what is open elsewhere since (`Recent::listed_beside`), listed in a tab shown
later, or deleted (`documents_there`).

A session two devices show at once is no shared screen: each reads the layout
as it starts and writes the whole of its own, so the last to write is what the
next start shows. `Recent` is merged at each write instead, with the open tabs
this device wrote last, so the tabs open on the other device are among this
one's closed ones, and open here too; until this device writes, the files list
what the other wrote last. A view open here that the other
had no room for, and detached, is the session's child again at the next write.

## View state

A view block is any block whose defined metadata names the editor that draws
it in `VIEW_EDITOR` (the editor's manifest `id`, not a block type), set with
`BlockMetadata::view(editor, name)`. That key is all anyone reads to know a
block is a view and which editor opens it (the host skips `DELETED_FROM` for
one, and a block's places leave views out).

The content is `be_block_content::EditorView { content, state }` (`VIEW_TYPE`, served
by workspace-ui's type module): the block shown, and a `LatestMap<StateKey, ViewState>`
the editor owns. Each kind of view state is a type implementing `ViewStateKind`
(`Schema + PartialEq`, `const ID: Uuid`, beside
`PresenceKind`), kept as its own entry under its id, so two devices writing
different kinds (the shell's layout and its recent tabs) merge without overwriting
each other; don't fold an editor's kinds into one struct. What an editor keeps of each of
many blocks (how the files list each folder) is a kind too, and never a list in one value: an entry's
key (`StateKey`) names a block beside the kind, so two editors that share the view, or two
devices, lose nothing of another block's. An entry stays once its block is gone, which nothing
tells a view. A value names blocks
through `ViewRef`s, encoded as references (`be_wasm_schema::Reference`), and
`references()` is `content` plus every one found in the entries: a
deleted child is blanked (`ViewRef::block()` reads `None`) and a replaced one
repointed in place, without the type knowing the value's type.

An editor learns its view block from `Open { view_block }`
(`ChildTarget::viewed_by(view)`). One that places editors it makes anew (a deck its slides, a
database its rows' pages) hands them its own, so how an editor shows its block (its camera, its
caret) is kept `of(editor.block_id())`: another block's lies in the same view. `editor.view_state::<K>()` is a `Copy` handle:
`get()` is tracked and returns `Ready<Option<K>>` (`Loading` until the view
block is read, `Ok(None)` when nothing is kept or there is no view block,
`Failed` when what is kept does not decode). Most kinds, and `keep`, start
afresh on `Failed` and write over it; only the shell's layout
keeps an unreadable value until it is reset.
`view_state::<K>().of(block)` is the same handle on what is kept of `block`, and `each()` reads
all of them. `set(Option<K>)` writes at once unless the value is the one
kept, skipping editability since view state is the viewer's own; while the view block is
loading it writes nothing, and what an editor shows then is not what was kept, so a control that
changes a kept value does nothing until it is read. `keep(restore,
current)` is the usual pairing: put back once, then write whatever is shown.
A handle made inside a `Loaded` makes it wait for the view block, while the
block is one the viewer can see (`Workspace::hold_for_saved_layout` makes one for the
shells, whose `Workspace` is made outside the boundary). An editor writes view state on every change (each scroll, each caret move) and
never debounces it, delays it or writes it only as it hides (the one
exception is a cache of data from an outside service, whose unchanged
readings are not written again until they age;
projects/be3/decisions/live_data_from_an_outside_service_is_not_block_content.md). What is
written reads back at once, and the framework (`Editor::set_view_state`) sends all
kinds in one edit once none was written for a second, or some waited five, or sooner as the editor
hides or closes or the app goes to the background or stops
(projects/be3/decisions/view_state_is_sent_once_it_is_still.md). A burst of writes on its way is folded into one put too
(`Document::absorb_operation` drops an unsent stamped put a later one to the
same key replaces). An editor on no content (the file tree,
workspace-ui) is opened on its own view block, names no `edits` in its
manifest, and so is never offered by Open with. `be_block::profile` holds the
shells' and file tree's ids.

Both shells are built from `projects/be3/crates/be-sdk-shell` (`Workspace`: tabs, views,
saved layout, block menus, dialogs, host panels). The layout is the session's
`SavedLayout` view state, its tabs' views `ViewRef`s. One that does not decode
is kept, not replaced: `Workspace` builds and saves nothing from it
(`unreadable_layout()`), and `WorkspaceDialogs` shows `workspace.layout` with
Copy report, Exit (`Workspace::exit`, `close-editor` on the shell's own block)
and Reset layout, so a build that can read the bytes still finds them.

A document's version history (be-app-workspace's `RevisionHistory`) opens from its More, or from the
frame's "Can't undo past here" (a page's too), in a pane beside it in its tab. There is one: it stays with the document it
was asked for, moves when asked for of another, and closes with its document. Nothing declares it at a
start, so a restart shows none.
