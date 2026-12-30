# Inside an editor's frame

What an editor draws and how the host's chrome, camera and dialogs fit around
it. [../adding_an_app.md](../adding_an_app.md) is the how-to; this covers the
parts that span many editors.

## The frame and its menu

An editor gets the whole frame and the framework draws nothing across it. When
the host asks for a top bar (`FrameSpec::top_bar`: `Shown` on a desktop,
`Hidden` on a phone, where the stacked dock's bar stands in, and for a frame
placed bare), the framework sends the host the frame's menu: undo, redo,
rename, share, the command palette, the editor's own commands, file details,
and Close for a child that took the frame over. An editor draws no undo, redo
or exit buttons of its own. They step the block's history, or what the
editor keeps itself (`Editor::keep_history`), as the files do: then what the editor adds comes before
them in the menu, also of what a narrow bar has room to pin. A shell's own view (a session) has
only what its editor adds, and those two if it keeps a history.

The host hears it as the view's `view-state`: `actions`, each command once
(`Action`: id, label, glyph name, first shortcut, enabled, checked, live), and
`menu`, a tree of `MenuEntry` that names them by id and says what only a menu
decides (its own wording, a radio mark, `MenuPin`, submenus, separators). The
whole state goes again when anything in it changes. Whatever shows a command
(this menu, a placer's copy of it, a dock tab's, the palette, a driver) runs it
with one input, `app-input.run-action` (view, id, anchor). The protocol knows nothing of
beui.

An editor adds its part while its view is built:
`add_to_menu(vec![MenuNode::action(&action), MenuNode::submenu(..), ..])`
over actions it registered; the part goes when the adding scope does. It joins
only its own frame's menu (`menu_scope`), though the app's other editors share its
document. Every
action is also in the command palette, and buttons and menu rows that take it
as their `action` prop share its label, enabled state, tick and shortcut
(projects/be3/guides/beui_keyboard.md, Actions and the command palette). An action with
`.pin(Pin::Icon | Pin::Label)` sits in the tab bar beside More. The canvas builds
its frame menu and context menu from the same submenus (`root/menu.rs`); the
text editor offers what does not fit its bar there.

The placer reads a child's menu as `ChildBlock`'s `handle.menu`
(`ChildState::frame`, mirrored as actions of its own that run the child's with
`Toolkit::run_action_of`). The workspace hands it to its dock with
`dock_menu`, adding what only it knows (References, Referenced by, Access)
before File details, so the same menu is behind a tab's More on a desktop and
the stacked bar on a phone.

Keys: undo owns Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y for the block only after the
focused control has had the key (so a text area keeps its own undo).
Ctrl+Shift+P opens the command palette: the host's when `open-block` says
`host-palette` (be-host's always does; see Actions and the palette below),
whose menu entry asks for it with `shell-message.open-palette`, otherwise the frame's
own, as in app tests. Intercepting actions reach an
instance whatever has the keyboard (projects/be3/guides/beui_keyboard.md); be-host honours
them for the shell's frame only. The system Back gesture reaches an app's
`on_back` handlers: the host sends it to the last screen it drew that has one,
so an editor's open sheet closes before the workspace leaves the file. Under a root, the
root's router hands it to the topmost screen whose window asks for it
(`window-requests.handles-back`), or to the surface of the root's own that captures presses over
them all, if one does (`Embedding::hand_back`).

`use_frame_anchor()` is the editor's tab, or the child's rect on a canvas, which a
dialog opened with `DialogAnchor::Rect` points at. What an action opens beside where
it was run from (a picker, the host's menu) takes `PickAnchor::of_action`: the button
pressed to run it, in the tab's bar or the app's own (`run_by`), which closes it as it
is pressed again, else the tab.

## Chrome and side panels

An editor draws its own chrome inside the frame. `editor.chrome_shown()` says
whether the host is showing this instance's chrome at all; a sidebar hides
when it reads false. That keeps one code path right for a tab, a block edited
live inside a canvas and a slide inside a deck. Mark panes and bars `chrome`
for it (below). The PDF and the deterministic game leave out their whole dock
instead, as no child takes their frame, and the presentation lays its stage out
in another way without it.

Name the node your content is in once with `editor.content(&node_ref)`. The
framework reports its rectangle after every layout; the host pans, zooms and
reads wheel gestures against it, so a wheel over a sidebar is not a wheel
over the content.

Side panels go in the editor's own dock (projects/be3/guides/beui/docking.md). A stage and a
side panel is all defaults:

```rust
view! {
    <Docking>
        <DockSplit>
            <DockPane stage=true>
                <DockTab><Track @node_ref={&content} editor /></DockTab>
            </DockPane>
            <DockPane chrome=true>
                <DockTab title="Audio"><ContentFileReplace editor .. /></DockTab>
            </DockPane>
        </DockSplit>
    </Docking>
}
```

The stage is bare and focused, every pane of a dock with a stage is locked, a
`chrome` pane leaves and a `chrome` `DockBar` stays declared but doesn't show while the frame hides the chrome, the split gives the
panel `SIDE_PANEL_WIDTH` so the stage takes what the frame gains, and the
panel's body is the standard panel (a `Scroll`, padding). Give an id
only to what the code names: the stage's tab when a `DockBar` hangs from it, a
tab `DockingLayout::show` brings forward, a pane or tab a test finds by its id.
A body that fills the panel itself (a list with its own scroll) takes `bare`;
a size is given only to differ. The canvas splits its stage with Inspector
above Layers; the deterministic game puts a History pane beside its board and
its seat picker in a `DockBar`. Audio, image, PDF, map, database
and game module are further examples. When the editor's dock joins the
workspace's ([children.md](children.md#docks-across-apps)) these panes become
the root's.

## Phones

Below `NARROW_WIDTH` (or short and narrow in landscape) the workspace's dock
stacks (`DockMode::Stacked`): one screen at a time, filling the window, with the
dock's stacked bar floating over its top. The app's view is as large as the
window and is offered what the bar covers as insets
(projects/be3/guides/beui/core.md, Insets): a `Scroll` and a `TextArea` that
reach the top run on beneath the bar and rest clear of it, a canvas in a `Bleed`
does too (projects/be3/guides/pan_and_zoom.md), and everything else is laid out
below it, so an editor writes nothing for it. An editor's own dock keeps its stage and gathers every other pane's tabs
into one foldable pane below it (beside it when wider than tall), so an editor
writes nothing for phones. `DockingLayout::show` brings a folded pane
forward, as the canvas's selection bar does with the Inspector.

Prefer one layout for both. The canvas keeps tools and zoom in `DockBar`s the
user can move to any edge or window, and the text editor its format bar beside
its bottom edge (`DockBarPlacement::Beside`): in a band of its own on a desktop,
and on a phone floating over the text above the on-screen keyboard, told to the
app as insets as the stacked bar is, so the text runs on beneath it and rests
clear of it. A `Toolbar`
outside a dock lies on what the app draws under it. `narrow_chrome()` tests the frame's width, which a desktop pane can be
too; `phone_layout()` says the shell lays out as on a phone (`Editor::on_phone`, which
every editor hears as the shell says it, `Shell::set_phone_layout`).

## Pan and zoom

`capabilities.pan_and_zoom` means the content has a view of its own. The host
owns that camera (projects/be3/guides/pan_and_zoom.md;
projects/be3/decisions/pan_and_zoom_camera_belongs_to_the_host.md): `editor.canvas()` is
the `CanvasView` a beui `Canvas` takes, in the points of the canvas the editor
names with `editor.name_canvas(&node_ref)`, and `editor.scale()` the zoom, both
set before every frame. The editor keeps no zoom or offset of its own and
asks to move the view with `editor.pan`, `zoom`, `reveal`, `fit` and
`keep_fitted`.

The host answers against whatever shows the instance, so the same controls
zoom a tab or, inside an infinite canvas, the canvas around it. A zoom readout
is true either way as long as it is read from the view it was given.

A `Canvas` places items; it does not transform them, so text inside keeps its
size. An editor whose content should grow with the zoom sizes its text by the
scale. A `Canvas` never told its view fills its space at scale one.

Wheel, pinch and middle- or space-drag over the content belong to the host,
read once for the outermost view under the pointer (a wheel over a block in a
canvas moves the canvas). `capabilities.pan` picks the gestures: `TwoFinger`
(default), `None`, or `OneFinger`, which also pans on a plain drag: the press
goes to the editor, which calls `editor.pan_drag()` when it pressed on nothing
of its own, and the host then cancels the pointer in the editor and pans with
no round trip. The map, game board and PDF editor do this.

## Making a new block

Every entry in the add-block menu is a manifest template, and the app makes
the block in `BeuiRoot::create_block`, handed a `Creation` whose `template()`
is the template id (`Creation::MAIN` for the plain block). A template may make
another type than its editor's (the presentation's slide templates make
canvases) and says so in the manifest.

The host opens an instance with no block; `creation.create(&content)` makes
the block Detached with its first content in one `CreateBlock`, and the host
then sets the parent, adds the reference and opens it in the same runtime.
Nothing is asked before the block is there: what it needs of the person it asks
on its own page once it is made. `create_block` may wait for what the app itself has,
as the game editor does for the module it was staged with; the block is there
when it answers.

A type whose block is a file names in its template's `file` which files it is
made of (a name, extensions and MIME types, which match its type's `BlobFile`).
Pressed, it opens the system's file chooser at once, over the picker, which stays
as it was if none is chosen; the host makes the block of the type with no editor,
as "Import a file…" does for a file of any kind by the type module that claims it
(projects/be3/guides/blocks/host.md, Exporting and importing). A type claims a kind of
file with `Registration::file`, or is only ever made of one chosen for it, with
`made_of_file`, as a game module is.

## Exporting

Every export of a block goes through the exporters its editor declares
(`be_sdk_beui::export`). The manifest names each under the editor's
`exporters` (`"png": {"label": "PNG image"}`; an editor with any lists
`ArtifactSettings` among its views), and `BeuiRoot::exporters` returns its
code: an `ExporterOf<C, S>`, where `C` is the block type it makes (an image
block's `ImageContent` for the canvas's PNG, the workspace's plain file,
`FileContent`, for its SVG) and `S` its settings, a `Schema` type whose fields
left out are its `Default`'s. `ExporterOf::new(name, prepare)` runs `prepare`
once on the source, given an editor reading it as an editor reads its own
block, in a scope that lasts as long as the export and has no document
(whatever the export reads the source through it makes there, never a
`CanvasState` or anything else that needs a window); what `prepare` returns
makes a `Made<C>` (the content and a name) from the settings, tracked,
`Loading` until all it read arrived. `.settings(component)` edits an
`ExportSettings<S>`, `.note` has the Export dialog say what the person would not
expect of the export, `.describe` says what an artifact is made with, and
`.initial(editor)` picks the settings an export from the open editor starts
from (the canvas: what is selected).

Registering an exporter gives the editor an `editor.export.<name>` action,
which the frame's menu lists (`Editor::export_actions` for the editor's own
menus). It asks the host for the block's Export dialog
(`Editor::export_block_with`, `block-command.export`), which the
instance drawing the window shows as a `SubregionContent::Export` child; the
host runs it in the app of the block's editor, open or not
(`opening-kind.export`), and be-sdk-beui draws it: the exporter's settings,
and where what it makes goes. **Save…** and **Copy** ask the host for the
made content's own file form (`file-of-content`, what `read-plain-file`
reads for a block holding it) and save or copy that. **Add to workspace**
makes the block in Unfiled as an artifact of the source
(`be_block_content::Artifact`: the source, the exporter, its settings and a
fingerprint of what it made) and opens it. The files pane's Export as
lists the type's exporters beside its own file and the block file
(`block_menu::ExportAs`), from the catalog, so it needs no editor open.

While an artifact is shown, the host keeps an artifact instance open in the
source's app, beside its other instances (`InstanceRole::Artifact`); it is
given no frame, only a pass each time it is woken. be-sdk-beui runs the
exporter there on the source and writes the artifact again whenever what it
makes changes, comparing fingerprints rather than content (a blob's
projection holds only its header), and renames it when the exporter's
`Made` says so. Its settings show in the `ArtifactSettings` view inside a
`DialogBody` with Cancel and Apply; the host stores them only on Apply, and
asks for a regeneration then. An export draws in no device's theme while it is made: a
theme is a setting the exporter stores (set from the host's when the dialog
opens), so every device makes the same artifact.

## View state

What the viewer would want back on reopening (where the text was scrolled and
the caret, which folders were open) is a `ViewStateKind` value in the editor's
view block, read and written with `editor.view_state::<K>()`
(projects/be3/guides/blocks/workspaces.md, View state). Write it on every change, from an
effect over what it describes: never debounce it, delay it on a timer, skip
writes to save edits, or save only as the editor hides: the framework sends one edit
once it is still for a second, and every five seconds until then. (Data from an outside service, kept in view state
as a cache, is the exception: an unchanged poll is not written again until the
copy ages, projects/be3/decisions/live_data_from_an_outside_service_is_not_block_content.md.)
Put it back once, the first time `get()` is no longer `Loading`, starting
afresh on `Failed` (`keep` does both; the text editor's `keep_position` waits
for its text too).

## Presence

`visible()` says whether the editor shows where its person sees it,
which is when a collaborative cursor is worth publishing and drawing: be-host
says so while a view of it is on screen, and under a root from when the root
opens it to show its block (`Forwarded::open`). `editor.show(Some(&value))` publishes a
`be_block_content::presence::PresenceKind` value through the replica (never saved,
removed when the instance closes); `editor.peers::<P>()` is everyone else's.
A peer never sees its own, so an editor never draws a cursor for the person
at the keyboard. `editor.people()` is everyone else who looks at the block, each with the
colour to draw what they show in: it follows from their seat in the session, the same on every
device, so a cursor says no colour. An editor whose kind says where its person is shows them in a bar
of its dock (`PeopleBar`), where a press on one goes to them.

beui has no IME output yet, so a beui editor cannot report an IME area.

## Actions and the palette

Each view's `view-state.actions` lists the actions registered in its window and those its
menu names; the main view's also every other its editor registered, in another of its
views or in no window, and none that only another editor of the app has.
`live` says whether one answers where the focus is; one only a menu names is not
live. It is sent whether or not anything asks the app to describe:
be-sdk-beui-platform follows the document's `PublishedActions`, which an effect
in beui's action registry keeps (`Actions::every_document_action`), and be-sdk
compares a view's state with what it last sent only once its actions or menu
changed, so a keystroke costs nothing here. The root keeps what each view last
said until its editor closes (`Embedded::actions_of`) and runs one only while
the view still offers it (`Embedded::run_action`). In the app, an id the view's
menu names runs as a pick from the menu, with the button pressed if one was; any other resolves
through `Actions::request_in`; both run it only if it is still enabled.
`BeuiTest::described_actions`, `menu_entry` and `run_action` do what the host
does.

The root draws the one palette (be-root's `guest/palette.rs`), over every app:
Ctrl+Shift+P opens it and, pressed again, closes it, as does
`shell-message.open-palette` from an editor. It lists the live actions of the
editor whose view has the keyboard, then of each editor placing it, outward,
each under its app's name, innermost first. Ids repeat across instances (each
has its Undo; the innermost lists first), never within one. Choosing one gives
the keyboard back to that view and runs it (`app-input.run-action`). The host's own
live actions follow (switch account, and the theme, which cycles the display
settings' theme through the system's, light and dark). It stays shut while the
session is locked, a dialog is open or onboarding shows. A containing app
takes a chord ahead of what it contains with a window capture action
(projects/be3/guides/beui_keyboard.md).

The workspace's Ctrl+K, whatever in it has the focus but a terminal, is an action of its own:
it opens the block picker to go to a file (projects/be3/guides/apps/host_services.md, Picking a block). Its other commands (Settings, Show files, New file) are
actions too, and the tab keys and Split right, Split down and Close tab are
beui-dock-host's (projects/be3/guides/beui/docking.md).

## Accessibility

Each composited view's `FrameReport` carries what changed of its AccessKit tree
(`description`, none when nothing did), in the view's points and the editor's own
node ids, whether or not anything reads it. be-sdk-beui-platform fills it from the document's
tree, so a beui editor needs only the labels and `@test_id`s it already has;
another framework fills `Frame::description` itself. The host renumbers the
nodes into its own tree, shows each view as a pane named after the app with its
actions, and sends it `app-input.node-action` and `.run-action`. The grafting is
be-sdk-app-host's (`accessibility::Graft`, one per view, on be-lib-geometry and
AccessKit), so any host of the protocol shows an app's tree as be-host does; the
host puts the pane under its own tree. A view's tree arrives as changes only, so
a host that leaves a pane out of its tree for a frame (a dock bar hidden while it
is carried) grafts it whole when it comes back: be-sdk-root's
`Embedding::describe` remembers which surfaces each window's tree held. A
document is one fragment of the window's tree, published once a frame
(`Context::accessibility().publish`).

A description sends only what the host does not hold (be-sdk-api's `SentTree`,
one per view, and one for be-root's window): a node unchanged since it was sent
is left out, and a node that changed leaves out what stayed, listed in
`description.kept` (`KeptNode`): its children when they are the same, and a long
value (a text area's) as its edit (`ValueSplice`). `Graft::update` puts them
back from the node it holds (`KeptNode::restore`), and refuses a kept node it
does not hold. A view starts a new `SentTree` whenever its `describe` number
changes, which be-sdk changes when the view's screen changes, since the host then
holds none of its tree: the document gathers that view's nodes whole and of the others
only what changed (`Context::accessibility().describe_whole`). be-sdk's
`merge_tree` carries `kept` through the frames between two reports. be-root's
`frame-done.accessibility` is such a description too.

An app's tree cannot crash or hang its host. `Graft::update` checks each update
against the tree it holds and refuses one AccessKit's consumer would panic on, as
`InvalidTree` names it: no root, a node defined twice, a child listed twice in
one update (by one parent or two), the root as a child, a cycle, a focus outside
the tree, and a text run AccessKit cannot read (children of its own: runs are leaves; no value, character lengths that
do not add up to it, word starts, positions or widths that do not fit its
characters), and a tree deeper than `MAX_DEPTH` (256), which AccessKit's adapters
filter through each node's ancestors: found once the update is taken, it empties the graft.
The check costs the update's size plus, for each child the update
gives a new parent, the walk up from that parent, which stops at a node already
walked this update. A refused update stops that app as a panic does (When an app
stops, projects/be3/guides/apps/runtime.md): be-sdk-root fails it with the
reason, and the rest of the window's tree stays as it was. The root's own tree is
checked the same way where be-host grafts it, and refusing it stops the root.

What depends on other nodes the graft decides as it sends a node, against the
tree as it is then (`translate`): a text selection whose ends are not text runs
strictly under its node is left out, and so is a line link that does not name a run
onwards in the tree (back, for `previous_on_line`) under the node holding the
run it links from, so following links always ends in that node's text. The app's
root is sent as a container, so neither ever names it. A run with no text is
sent as a run only as the one run of every node above it that holds text (a text
input, label, document, terminal, or a node with a selection), else as a
container, as AccessKit steps from run to run without a bound and never past an
empty one. A node with no run under it is sent without `SetTextSelection`, and no
node offers it for its children. A run moved under another parent is sent as a
new node, so a range a screen reader kept over it is let go. It numbers the tree in preorder once each time its shape changes, a node's
role changing included, and resends every node then, so these cost a lookup each.

A child never defined, and a node neither in the tree nor anyone's child, are
refused like the rest. A child that a node of the update takes from a
parent the update leaves as it is becomes the new parent's, as AccessKit takes
it, and what an update cuts off from the root is let go. Ids are the app's own,
renumbered into a document of the graft's, and a graft node's `tree_id` is
cleared, so an app reaches no other tree.

## Holding the pointer and sound

`unstyled::PointerLock` (projects/be3/guides/beui/components.md) asks the host (`WindowRequests::pointer_locked`) to
hide and hold the pointer while the editor reads motion (the scene_3d
editor). The host holds it while any screen asks, so a closed instance cannot
leave it trapped.

An app plays sound itself: be-lib-audio-play's `Player` decodes a file in the
guest (symphonia) and writes it as PCM to an `audio::Output`, the stream of
`be3:capabilities`' `audio`, which the root grants every app it embeds and the
host plays on the device's output (natively be-host-audio, over cpal; on the
web an AudioWorklet on the page,
projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md; a
host with no output says so when the stream opens). The host
decodes nothing. A player's status changes only when playback starts, pauses,
resumes, ends or fails, with where it was then, read from the stream
(`played`) at those moments alone; the editor advances the position on its own
clock between. An editor loads the bytes again after its content changes. In
tests, be-sdk-test answers the capability over a recording output
(`BeuiTest::sound`).
