# Placing children

An editor puts another block's editor (another app, any number of levels deep),
a program window, a host panel or a picker inside its own view. The host runs
the child and composites it; the placer only reserves the space and says how
the child should behave.

## Subregion and ChildBlock

`<Subregion placed={Some(content)}>` reserves a rectangle and asks the host to
fill it with a `SubregionContent`: a block's editor, a web view, a host panel,
a program window, a template being made, an artifact's settings, a picker or
a rename form. `<ChildBlock>` is the `Subregion` for a block. It reserves its
space with beui's `Embed` node, and the framework turns the rect and clip
that node was laid out in into one placement per frame.

The subtree between `ChildBlock`'s tags is drawn inside the rectangle and is
handed a `ChildBlockHandle` whose `ReadSignal<ChildState>` says what the host
made of the child: whether it is available (a block already open above this
editor is refused, with `error` saying so), its intrinsic size, aspect ratio,
manifest `interaction`, capabilities and resize rules, and for a program
window its title, icon and attention counters. A placeholder is a frame
whose visibility follows that signal, not a branch in the view. `on_state`
reports the same to the editor around it (how a stage sizes itself to a
slide's aspect ratio).

The host draws a notice in place of a child it cannot show: no access, a key
not shared yet, or, offline, a block this device has never read
(`BlockInfo::out_of_reach`), which opens once the host reconnects.

The host runs a bounded number of children as editors and draws the rest as
previews, so place only the children that are visible.

Under be-host's own UI, a block placed in several places at once shares one
editor instance, the one
under the block's own id that the host's own requests (focus, menus, renaming a
new block) reach, so a shared instance draws one view for all of them. A
placement that asks for another editor than the one holding the block (a
settings page in a tab beside the settings list) gets an instance of its own,
a twin under a key of its own in be-host's `Editors` (`compositor/editors.rs`;
`Editors::block` maps it back), closed when that placement goes. Previews are
never twinned. Under a root each place gets a live editor of its own instead,
the rule going forward (below).

## Under a root

Under the root the root shows an
embedded editor's children, not be-host's compositor. be-sdk-root's `Children`
reads each view's placements from the app's layout commits
(`Embedded::placed`). It settles them as a frame starts, and again once the
apps it awaited answered, before it draws (be-root's `session_frame`), so a
child shows where it is placed in the frame that placed it, as be-host lays out
again with its apps' answers. It shows each block child placed to run its editor as
that block's editor, which the stack's instance opens and serves as it does the root's
other editors (`be3:stack`'s `open-editor`, and `stack.close-editor` once no
place shows it). Each staged app runs once for every child, holding every
editor of it the root shows, each asked for screens of its own; the app
showing the session's block is not one of them. Each place gets a live editor
of its own: a block placed twice is edited in each place, as two editor views
of one open block each get their own, and what one changes reaches the other
through the block. Its screen is the size of its place, at its
placer's raster, composited under the placer's layer (over it when placed
`Above`), and the placer is hit everywhere but where a child that takes input
is. The root tells the host through `be3:stack`'s `show-children` which
editor shows each child, and the host makes each child's status from that
editor's manifest and tells the placer, as it does for its own children.

The keyboard follows the same rules as under be-host (Focus, below): the root
reads each editor's `keyboard-ask` from the placements it settles and, once the
frame's layers are drawn, moves the keyboard into the child's layer, or out of
the placer's screen until the child shows (`Children::keyboard`), while
nothing outside the editor took it meanwhile and the editor has no view anchored (a
press on a dock tab's menu button both gives the tab the keyboard and opens the menu,
which keeps it, as under be-host, where the menu opens after the ask); a host panel the root draws
takes it in the layer of the root's own surface drawing it, once drawn. Placers
hear `child-focused` through `be3:root`'s `host.tell-placer`, and a press outside an
active child takes it back (`Children::revoke`); an Escape the child leaves to
its placer does not, so the keyboard stays where it is. Where the focus is, which every
editor hears (`editor-event.focus-changed`, a settings list marking the page shown beside
it), the root works out as be-host's shell does: from what the session's editor last said
(`shell-message.focused`) on into the child it places showing that block, and so on while
each says a block of its own (`Children::tell_focus`), and tells its host that as its
shell's report, which the host makes the focus every editor it serves hears
(`Forwarded::shell_focus`).

A child that takes its placer's frame (below), the first that could in the
placer's content view and only once it shows its screen, is asked for a screen
the size of its placer's, with the placer's frame drawn and its placed rect as
the frame's `content` (`framing_screen`), and shown over the placer, which is
asked for its view with no chrome meanwhile (`Children::withdraw_chrome`). It
is hit everywhere but where its content shows outside its placed rect, so a
press there reaches the placer and takes the frame back, as Escape in the
placer does, from every child of that view that could take it.

Docks join as under be-host (Docks across apps, below): the outermost
`Children` holds one be-sdk-app-host `Docks` for every editor it shows, hears
what each app's docks say once its placements are in (`Embedded::take_docks`),
and hands the root's host what the docks have for each editor through
`be3:stack`'s `dock`, which the host's `Forwarded` answers the editor's
dock watch with. A child placed in a dock tab's body is asked for its frame
`docked`, and stays open while the dock hosting it keeps it, placed or not. The
bodies of a joined dock's tabs and bars the outermost dock places
(`ChildContent::DockTab`) are shown as the owning editor's views, each another
screen of its app placed `Dock`, framed where it holds the editor's content.

An editor that presents (`editor.present(true)`, `shell-message.present`) is shown by the
root as be-host's own UI shows it: its main view over the whole window, its frame drawn with no
top bar, asked for at the window's metrics (`be_sdk_root::set_window`) and for nothing else, its
layers and its children's drawn over everything of the session's (`presented_layers`); the
window goes fullscreen (`frame-done.fullscreen`), it takes the keyboard, and a press in it
gives the keyboard to nothing else. Its host words `presenting-changed` from the `present` the
root relays; every child within it hears it is presented (`Children::tell_presented`, which
`Forwarded::tell` makes the host's `presented`), so a slide's canvas hides its tools. Escape,
which the root intercepts meanwhile, and the system back stop it (`Embedded::stop_presenting`),
and the layer that had the keyboard gets it back.

A child placed as a preview runs its editor too, asked for its preview view the
size of its place (`preview_screen`, capped as be-host caps a preview), but it
is a picture, not a layer: the root names one for each frame the editor presents
that view (`shown-child.picture`: the surface and an image id). The root holds
which pictures each placer's app has (be-sdk-root's `children::pictures`): it
asks the host to offer a copy of that surface under the id
(`host.offer-picture`), tells its size once offered
(`preview-picture.offered`), keeps naming the picture offered before while a
new one is offered, so a re-presented preview never shows as waiting, and
withdraws each picture no child names (`host.withdraw-picture`). The host only
copies the pixels between instances on the GPU (`Sandbox::offer_surface`, be-host's
`serve_thumbnails`). be-host-blocks' `child_status` words `ChildPreview::Image`
from `offered`, which be-sdk-beui draws as it does under be-host. The root's paintings
put the preview's own painting where the placer drew the image
(`Children::pictures`, `with_pictures` in be-root). A present lists the screens
painted while their view still waited for something it shows
(`presented-frame.loading`: for a preview view, be-sdk-beui's `Loads`, held by
each `LoadingPane` and each child preview still waiting for its picture), which
be-sdk-root reads as `Embedded::loading`, so a picture kept as a thumbnail is
taken from a frame that shows the content. The web's sandbox offers no
pictures yet, so there a root's preview stays waiting. One whose editor draws no
preview runs no app, and its placer draws the block's label
(`ChildPreview::Label`). Promoted,
it keeps its editor, asked for its main view instead. A child placed in a
preview view is a preview too, and an editor shown only as a preview has no
dock, as under be-host.

A block a root's editor opens (`open-block`) goes to the editor that handles
show requests, as under be-host: the nearest of the asking editor and those
placing it, which the root names in `stack.show-children`, whose manifest
accepts them, else the editor showing the session's block. A root that reaches
the stack through its instance asks it (`be3:stack`'s `open-block`), which routes
it alike among the editors it opened (be-host-blocks' `placing::handler`), as it
routes what those editors raise themselves: a block one opens, a share, export or
history dialog (shown in the session's editor), undo, redo, leaving, artifacts,
an editor closing itself, and moving, deleting, placing or restoring blocks
(be-host-blocks' `transfers`, as be-host runs them). Closing the session or another's
editor waits for the root to hear it. The
root tells
every app it embeds the catalog, which names block types and draws their
icons: the stack's (`block-types`, through its host or its instance; the apps
staged, their block types, templates and editors) with the editors of the
programs its host lists (`be3:root`'s `host.program-editors`), merged in
be-sdk-root's `embedded` (`hear_types`). A child placed by its parent
without a frame of its own keeps no camera, as under be-host (guides/pan_and_zoom.md,
Who owns the camera): the root hands a pan-and-zoom editor its view (its
content's rect at that rect's scale over the size its content wants) with the
screens it asks of its app (`Embedded::set_view`).

A child is drawn where it was placed as under be-host: turned by its
`rotation` about the middle of its place and faded by its `opacity` (its own
children with it, since each layer is placed through its placer's transform).
One placed with an intrinsic size, whose editor does not pan and zoom, is laid
out at its place's size over the zoom that fits that size in it and drawn at
that zoom (`child_screen`), and the stack's instance tells its editor that size
(`stack.assign-size`, the `resized` event be-host sends). One placed to `fit`
its content is asked for at most that room, drawn from its place's top left
clipped to its place, and its placer hears the room its layout said it used
(`layout-commit.sizes`) as its status's `intrinsic`. A view's occluders give the placer the presses over the children
placed before them; they hide a child placed below its placer only because
the placer draws over it there, so under a root none hides a child placed
`Above`, which shows over them and keeps its presses. They order a view's content and nothing above
it: a child placed in an anchored view (a menu's or popover's, such as the add
menu's picker) is in a layer over everything its placers hold, so no placer's
occluder hides it, and a splitter beneath an open menu sees no hover, cursor or
press. Under be-host's own UI a child inherits its placers' occluders except
in an anchored view (`HostedChild` in `compositor/editors.rs`); a root routes
each layer on its own, so the menu's layer takes the pointer over its area.

What an editor tells the shell reaches the root, which acts on it as be-host
does: its menus go to the docks and to the status of a child whose frame it
draws (`shown-child.menu`), an ask for its details goes to the docks or its
placer, a pick from a child's menu goes to the editor drawing that child's
frame, and `leave-frame` gives the frame back. A block an editor drags
(`drag-block`) is carried by the router of the window its press is in
(be-lib-input-router's `start_drag`) over the views under the pointer that take
a drag, each told through the stack's instance (`stack.tell-editor`, `editor-event.drag`),
dropped on release and put down by Escape.

A picker, a rename form or an Export dialog an editor places is a dialog the
root opens, like a block's editor, in the editor that runs it (`be3:root`'s
`shown.dialog`), its placer's own; what it tells the shell that its placer's
status says (its pick, its answer) the root relays to the stack's instance
(`stack.tell-shell`). It is available at once, as under be-host, and registers
no dock. A creation child is opened the same way, in the template's editor:
the placer's `commit-child` reaches the host through the root, which makes the
block once the editor is open, and the child's status says how far it got. An
artifact's settings open in the editor that exports its source, at its
settings view, whose edits (`ArtifactEdited`) the root relays too; their commit
applies the draft to the artifact. A placer commits a dialog in the layout
that removes it, so a commit still reaches the editor of a child let go of in
the same settle.

The root hands every view an anchor space (`screen-request.anchor-space`): the
session's screen anchors anywhere in the window, and a child hands on its
placer's, moved to its place and scaled by its zoom. So an editor's menus,
popovers and sheets open as anchored views (guides/apps/framework.md, Anchored
views), which the root shows over everything the session places, at the rect
the app reported (`Embedded::anchored`, `Children::anchored_layers`), each a
placer of the children placed in it, as a popover places a picker, stacked in
the order they opened across apps. One that asks for the keyboard gives it to
the child placed in it once that shows, else the screen of the view it hangs
from keeps it and hands its keys on; that screen takes it back once the view
closes. A press closes what be-sdk-app-host's `anchored::dismissed_by_press`
says, as be-host's compositor does, where each view takes presses
(`frame-report.floating`), told to the app as `input-batch.dismissed`.

Host panels are the root's to draw: be-sdk-root lists each placed
(`Children::panels`, a `PanelPlace` each) and the root shows a layer of its
own in each place (`Children::show_panels`), framed and cut out like a
child's. be-root draws Performance and Menu as be-host does and says the
others are not drawn yet. Its menu lists every panel and asks the session's
editor to show one (`stack.show-panel`), as be-host asks its shell; it has no
statistics overlay of its own. Its menu and a Menu panel are built one way
(`MenuParts`) and follow the host's views as they change; the Performance
panels share one feed of the host's statistics, watched while any shows.

Program windows are the host's to draw: be-sdk-root shows each placed
(`child-content.window`) as a `Surface::Host` layer of its window at its place,
framed and cut out like a panel, whose pixels are the window's logical pixels,
so its size is the size the host configures the window to (be-host's
`RootShell`, guides/desktop.md). What the router delivers to that layer the
root hands its host with its frame (`Embedding::take_host_input`,
`frame-done.host-input`), in the window's logical pixels, for the host to hand
the program. The root hears each program window's state from its host (`host.windows`, a
standing watch) and puts it in the window child it tells (`shown-child.window`);
be-host-blocks' `child_status` words the child's status from it (its title,
icon, raises, bell, minimizes, full screen ask, notice), available to the shell
(the session's editor) alone; a `close-child` of one the root carries out itself,
asking its host to close the window (`host.close-window`). What
any editor it embeds copies (`shell-message.copy`) it relays the same way, and
the host puts it on the clipboard as it does an app's of its own. Web
views are not there yet (no host has a web view backend): a child of another kind the placer hears is
unavailable.

## Drawing order

A child is drawn under the app's own surface with its space cut out, so
anything drawn after it (a handle, a drag ghost, a dock's ghost of where a
carried tab lands, a carried tool bar, a menu) covers it. Active, live and
in-place children are drawn this way too, under be-host's own UI as under a
root, so feedback an editor draws over its children needs no layer of its
own: draw it after them. Only two kinds of child go over the app's pixels
(decisions/a_child_lies_under_its_placer_unless_it_takes_its_frame_or_is_placed_above.md).
One is a child that takes the frame (below), which gives the frame back at
any press outside it, so it is no longer over when the placer's own drag
starts (but not for a drag from the system, which starts with no press). The other is a translucent child, which cannot composite under a hole:
place it with `layer=ChildLayer::Above`, which composites over the app's
pixels and cannot be drawn over. An overlay of the editor's covers children
painted beneath it for drawing and for the pointer, but not the children
inside it.

The windows a view opens go over its marks and under its overlays
(`frame-report.marks`, `floating-painted`), so a window carried over the
desktop's bars passes under them. A root draws the session's overlays again
over its windows as layers of the same surface clipped to each
(`Embedded::overlay_layers`), which take presses there but not the keyboard.

## Modes

- **Passive** (default): the editor keeps every click. Promoting it to
  `ChildMode::Active` (a double-click, an Edit button) hands it input; the
  host takes that away on a click outside. An Escape the placer does not
  handle takes back only the frame the child took over, keeping it active and
  the keyboard where it is, under be-host as under a root. A promotion made during a
  press that began over the child replays that press in the child from where
  it went down (`be-host/src/compositor/app_view/handoff.rs`, and under a root
  be-sdk-root's `handoff`, which also gives the child the keyboard and waits for
  one that takes the frame to be drawn at its new size and, if it pans and zooms,
  laid out with its new view, `frame-report.laid-view`); a press already
  released is replayed only within half a second.
- **Live**: the child is the whole of what the editor shows (the slide a
  presentation edits), live from placement, never taken away.
- **InPlace**: live from placement but never takes the frame and draws no
  chrome. With an intrinsic size it keeps its layout size and is rendered at
  the placed rect's zoom, so it grows with a canvas's camera without laying
  out again. A canvas places a checklist this way, and an image or another
  canvas passive.
- **Preview**: the host draws the block's preview rather than running its
  editor (a filmstrip). Under be-host's own UI a block previewed in several
  places at once is drawn once, at the largest, and each place shows its
  part; under a root each place opens a preview of its own.

`own_frame=true` gives a child a frame of its own inside its rectangle, where
it draws its own toolbar and sidebars while the placer keeps its whole frame.
With a `top_bar` it also offers its parent the frame's menu; that is how every
workspace tab gets one and the file pane does not.

## A child that takes the frame

An Active or Live child takes the frame over: it is handed the frame the
placer had, draws every chrome band, and draws its content at the rect it was
placed at. The placer draws no chrome while that lasts and its content takes
the whole frame; its camera is untouched, so the child's rect stays where it
was on screen. Clicking or focusing a child never moves or resizes it, even
one zoomed to fill the view, and neither does a side panel opening, closing or
moving around it: a panel covering part of it keeps covering it, and the
person zooms out to see it. An editor cannot keep a band while a child has the
frame.

Clicks on the child's chrome belong to the child. A click on the rest of the
frame, or on the child's content outside its placed rect (which is where the
parent's world shows; `editor.placed_content()` tells the child that rect so a
canvas clips there), falls through to the placer and takes the frame back,
as do Escape and the framework's exit.

When the placer's dock has joined the root, the child's bars join the pane of
the tab whose frame it took, in place of the placer's bars, which come back
when the child lets go (`DockDeclaration::splice_bars`). Neither editor writes
code for this.

An editor that keeps its own chrome while a child is edited places it with
`own_frame` in a tab of its dock instead. The presentation does this: a
locked filmstrip, a stage tab whose body places the slide with `own_frame`,
a notes tab under it placing the slide's notes block the same way, and its
toolbar as a `DockBar` lent to the slide canvas's pane.

## Focus

When the host gives the keyboard to a child, every instance above it hears which
of its children it went into (`ChildBlock`'s `on_focus`): a press inside a child
never reaches the placer. A `ChildBlock` or `Subregion` in a dock tab shows that
tab when it hears this (`DockTabControl::content_focused`, so a dock that stops
showing the tab hands the keyboard to the one shown in its place), and one in an
empty pane's view focuses that pane, so a press in a child (a joined dock's tab
body or empty pane included) focuses what holds it and brings its window in
front; `on_focus` is for anything more. A child that takes a press without the
keyboard (one being presented) brings nothing forward.

Under the root a placer hears `child-focused` (`Session::follow_focus`) when a press that
takes the keyboard lands in its child, even the child it last heard of, and when the
keyboard goes into another of its children, or back into one after leaving them. Layers
coming and going inside one child (a picker its editor placed closing back to the editor)
never tell its placer again. So each tell follows from a press or a move of the keyboard,
and what an app does in answer to a press (opening a tab, which a dock focuses as it
inserts it) reaches the placer after the tell, whenever each arrives: which pane ends
focused follows the order things happened, not their timing.

The other way, an editor asks that a child take the keyboard in the child's
placement, never by a call: `ChildBlock` and `Subregion` take a `keyboard`
count, which only grows, and each time it grows above the highest it reached
the placement carries the editor's next `keyboard-ask` serial (be-sdk-beui's
`register_child`). A `ChildBlock` or
`Subregion` in a dock tab adds one each time the dock gives that tab the
keyboard or brings its window forward, while it shows a child that takes input
(an active or live block, a dock tab's body, a program window, a host panel) and
no popover or keyboard-taking layer of the editor's is open. An editor that
makes a block to type into ("Add notes") places its child with a count of one
once it places it; a program tab counts its window's raises and calls for
attention.

The host acts on the layout commit that carries a serial above every one it
acted on for the editor (be-host-runtime's `Instances::hear_keyboard_asks`,
which names the child to the compositor with `InstanceEvent::KeyboardAsked`,
one an editor per commit; a restarted app's editor counts from 1 again). The
ask ends without moving anything if, at that commit, a view that takes the
keyboard is open or the keyboard is outside the placer's views and the
children they show (`ask_at_commit`); an ask still waiting ends when its child
is no longer placed (`KeyboardAsked(None)`) or its app fails. A
child whose view is up takes the keyboard at once, if it is inside the
placer's views or the children they show and no view that takes the keyboard
is open, so it never steals focus from elsewhere (be-host's
`focus_when_given`). The view that takes it is the one showing the child's
content (`asks::acts`): a joined editor's content shows in a dock tab body the
placer places as a child of its own, beside its bars, so an ask for the joined
child, its tab or one of its bars lands in that body, never in a bar or the
main view left placed and shown nowhere. A view an ask gives the keyboard
hands it on to the one child it places live with a frame of its own over at
least four fifths of it (a workspace's Files tab, whose view is Files alone),
as an ask of its editor's would, once that child is placed and while the view
still holds the keyboard (be-host's `filling_child`, the root's
`Children::hand_on`). For a child whose view is not up yet (not built, or its
app has not laid it out), the keyboard leaves the placer's own view at once
(`keyboard_into_child`; one already in another of its children stays there),
and the child's view takes it once it is up, while nothing outside the
editor took it meanwhile. Keys typed in between reach nothing. An app that does not run yet
still hears which view has the keyboard (`Input::Focus`), so it focuses the
field once it runs. A window child (a program window) takes the keyboard from
the host directly.

Keys are never held (decisions/keys_are_never_held.md): a key goes to whatever
has the keyboard when it is routed, and one routed to a child whose app does
not run yet is dropped, as is everything an app that is not running would hear
but where the keyboard is.
Nothing waits for an editor to claim a key or the keyboard.

The keyboard is kept by view, not by the node that catches its input: when the
host builds a view's catcher again (a late child placed in a new pane), the new
one takes the keyboard back, unless it went elsewhere meanwhile. A child never
reads what its placer's view stores (`Placer` names the app with a plain
string), as a child's effects can outlive the placer's view.

A joined editor's content moves from its main view, which stays placed but is
shown nowhere, into its dock tab view, built after the main view goes. That
view takes over the keyboard the main view had (`keyboard_follows_content` in
be-host's `app_view.rs`; the runtime's `content_moved` finds where the content
moved). A catcher taken down with the keyboard tells its app that view lost it
(`Input::Focus(false)`), as the catcher would, so the app does not count the
main view, shown nowhere, as holding the keyboard; one built for the view again
gives it back.

An empty text block given the keyboard puts its caret in its text. It reads its
own views' keyboard (`Editor::has_keyboard`), not the document's
(`use_document_keyboard`): an app's instances share one document, and an
instance reading the document's would act on a keyboard given to another.

## Docks across apps

An editor whose layout is a beui `Docking` placed inside a tab of another
app's dock joins that dock, as nested docks do in-process
(guides/beui/docking.md, Nested docks and the host seam). The protocol is in `crates/be-sdk-api/PROTOCOL.md`
("Docks cross apps"); be-sdk-beui does the app's part and the editor writes
nothing but its `Docking`.

- An instance whose frame is placed docked declares its dock
  (`EditorHost::declare_dock`) instead of drawing it. Each tab body is built
  where the host shows that tab's view, with that view's window as
  `use_window()`, so its size, key scopes and the menus it opens are the
  tab's.
- The root hosts each child's declaration as a pinned group in place of the
  tab. `Docks` (`be-sdk-app-host/src/docks.rs`, which be-host-runtime holds one
  of) routes docks between instances,
  applying a commit's child placements before its dock messages.
- The tab body holding the editor's content is where the host keeps its
  camera, chrome and frame takeovers, so a joined canvas pans and hands its
  frame to a card as it does alone.
- A joined editor's tool bar (`DockBar`) shows in the root's band at the size
  it measured, squeezed along its run where the band is shorter (a phone's),
  so its surface scrolls instead of being cut off.
- A joined frame shows no main view of its own, so its dock tab views carry
  `FrameSpec::phone` too: on a phone it lays out, and opens Rename as a sheet,
  as an editor on its own does.
- A child keeps its child id while its body moves between views, and stays
  docked while its placer hosts it, after (`DockHold`), and while the placer
  is off screen, so it is never rebuilt undocked in between.
- Each docked editor's own layout is saved by be-sdk-beui
  (`docked/saved.rs`) in this device's `DisplaySettings`, keyed by block type
  and dock, and restored whenever the setting changes, so every open
  instance follows the last one moved. A joined dock's root takes a restore
  frames after it is asked, reporting meanwhile the layout of each
  declaration it heard, so the keeper saves nothing until the root says it
  has taken every restore the dock asked for (`DockHosted::restored`,
  `EditorHost::dock_restored`). It stops waiting as soon as the root says
  so, whatever the root then hosts, and the host never leaves it waiting:
  it counts as taken a restore that reaches no root, whose root lets the
  child go or stops being the root (it joins another dock, or the child's
  declaration is withdrawn from it), or whose root goes away. The root counts a descendant's restore when it grafts it, which
  waits until it hosts the descendant's group, holding back only that
  descendant's later requests (and its own descendants'), and drops one for a
  group the child no longer declares. A dock that does not join is wrapped
  in a `DockHost` and kept under the same key (`DockKeeper`), so a bar moved
  in one place shows there everywhere. An editor that saves its own dock
  (be-sdk-shell's `Workspace`) provides `DockKeeper::none()`.

## Program windows and host panels

The host's debugging panels (`HostPanel`) are drawn by the host (under a
root, by the root; see Under a root) but placed by the workspace as dock
windows holding `SubregionContent::Host(panel)`. A host panel takes the
keyboard as any child that takes input does, from its placer's ask or a press,
and its placer hears `child-focused` for it: be-host focuses the panel in its
own document (`drawn_child_takes_asked_keyboard`), and a root moves the keyboard
into the surface it draws the panel in.

Program windows are placed the same way. On Linux the host is a Wayland
compositor (guides/desktop/wayland.md); `editor.watch::<WindowsWatch>()` lists
its windows, answered only to the shell; any app may watch `OpenProgramsWatch`, the programs
with windows open, without the windows. be-sdk-shell's `Workspace` gives each
top window a program tab holding `SubregionContent::Window(id)`, and a window
with a parent a `DockDialog` hanging from its tab. The rest (title, icon,
raise, fullscreen, attention) is the child's `ChildState`, reported only while
placed, so the workspace keeps what each tab last heard. Closing a tab is
`close-child`, which asks the program to close; the tab goes when the window
does. A modal dialog keeps input off its parent on the host's side too.

The desktop's `DockHost` uses Super as its drag modifier, so Super+drag moves
a floating window even over a program. For that the press must reach the app:
be-sdk-beui reports the document's press claims with every frame
(`FrameReport::claims`), which take those presses before any child under them:
under a root its layer carries them (be-lib-layers' `LayerInput::claims`) and
the router hands such a press to the outermost layer claiming it, telling it
the modifiers held; under be-host's own UI its `AppView` claims them
(guides/beui_keyboard.md, One input path). A client's own
`xdg_toplevel.move` and resize requests are not honoured.
