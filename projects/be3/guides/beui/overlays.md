# Overlays and layers

Everything that floats over a document. The machinery is in beui-core
(`layer.rs` for the layer list and stacking, `focus_scope.rs`, `escape.rs` for
layers that leave their window, `base/overlay.rs` for layout and placement);
the shared enums (`InertBelow`, `LayerLevel`, `Placement`, `OverlayAnchor`,
`Dismiss`, `LayerSpace`, `EscapedLayer`) are in `beui_types::layer`; the base
`Overlay`, the `WindowLayer` a host may show as a window of its own, and the
`Backdrop` that marks an overlay's scrim are in
`beui-view/src/components/overlay.rs`. Unstyled's
`Overlay` (`layer_stack.rs`) puts the layer policy, presence and
`OverlaysWithin` (`presence.rs`) over it; every component that floats uses it, and
`styled::Overlay` is it. Components built on it (`Modal`,
`Dialog`, `Toasts`, `BackSlide`, `Floating`, `Collection`, menus, popovers) are in
beui-components-unstyled with faces in beui-components-styled. Tests are in
`projects/be3/crates/beui-host/src/tests/`.

## The layer tree

Every open overlay is a layer. A layer's parent is the layer holding the node
it hangs from (its anchor node if it has one, else the overlay node itself);
the document root is the bottom layer. `Document::layers()` is that tree as one
list, bottom to top, recomputed only when the tree or the layers change. Paint,
hit testing, focus, Escape, back and key dispatch all walk it.

Stacking:

- Children sit above their parent and rise with it.
- Among siblings, layers that block everything sit above those that don't;
  otherwise they are in the order they were opened or raised
  (`Document::raise_overlay`). Raising a window therefore never lifts it over
  a dialog.
- `LayerLevel` puts a layer and everything above it over every layer of a lower
  level: `Raised` (a dock's floating tool bars), `Latest` (toasts), `Top` (drag
  preview, the level toast). A layer that blocks everything is at least
  `Latest`, so menus and modals open over the bars, and toasts, menus and
  modals lie in the order they came: a toast comes over the dialog that is
  open, where it can be pressed, and what is opened after it covers it. Both
  cores order the layers by `beui_types::layer::stack_key`.
- Opening a layer raises it and every layer it hangs in, so a menu opened in a
  covered window brings that window up. An `Inert` layer rises alone, so a
  tooltip leaves its window where it was.

## Anchors and placement

An overlay is anchored (`OverlayAnchor`) to a node, a point, a rect, or a
`Pinned` rect that follows a node as it moves.

`Placement::Beside { side, align, gap, margin }` is the anchored placement:
`side` is `AnchorSide::{Above, Below, Left, Right}`, `align` lines it up with
the anchor's start edge, centre or end edge (`AnchorAlign`), `gap` keeps it off
the anchor and `margin` off the window's edges. The constants
`Placement::BELOW_START`, `ABOVE_CENTER`, `LEFT_END` and the rest name all
twelve with no gap; `.gap(n)` and `.margin(n)` add them. It opens on its side,
or on the other when only that one has room, and when neither has room takes
the roomier one and shrinks (scrolling what it holds), so it never covers its
anchor: completions, tooltips and popovers keep their input or button in view.
Only above and below shrink: to the left or right (a submenu) rows don't scroll
sideways, so it keeps its width and shifts into the window over its anchor.
Along its side it shifts to stay in the window. `layer::room` is how much room
it will get there (like Floating UI's `size`); the native core measures its
content in that room, and content can size itself to it before it opens.
`Placement::Menu`, which menus (`MenuPopup`, context menus) use, opens a gap off its anchor, lined up with the end of it
that `MenuAlign` says (`Placement::MENU` with its start, a menu of a bar's piece with its end) or, without the room, with the other. It
covers its anchor when neither side has room, as low as the window
allows, and shrinks only when it is taller than the window
(`layer::resolve_rect`). In a `PopupArea` menus and popovers go to its
`placement` instead: the desktop bar's own, which must not hide the bar. The HTML core places a `Menu` and a `Beside` from its
measured size through `layer::resolve_rect`, as the native core does: CSS
anchor positioning cannot cover an anchor, and its fallbacks re-align a box
instead of shifting it and ignore the margin. So an open one there moves only
when beui lays out again, not as a DOM scroller under its anchor scrolls.
beui-demo's Placements sample and its `placements.drive` twin check the two
cores agree near the window's corner. Something placed at a point rather than
beside anything (the dock's drop marker) is `At`.

`bounds` (window coordinates) narrows the room an overlay is placed, flipped,
shifted and shrunk in. No popup component takes it: a part of the window whose popups must stay
in some area (a desktop's bar, on its own display and clear of itself) provides that area once,
as a `PopupArea` context. The HTML core ignores it, and
caps menus and `Beside` overlays with a `max-width` and `max-height` from
`layer::room`.

An overlay `Beside` its anchor above or below it with a `pointer` frame stands
that frame `gap` off the anchor and can point a beak at it (a `Popover`'s
`beak`; `Placement::CARD`, below the centre with a gap and margin, is a small dialog's, a dock
dialog's and an editor's child popover's). The beak lies outside the content's
frame and takes no room, so give it room with padding: an app's host draws
whatever lies outside an overlay's content under the editors it holds.

Text-area completions and inline widget popups stay non-modal on touch: they
open `Beside` their field as on a mouse, not as a sheet. Sheets are modal, and
these must leave the field they belong to live, so this is decided, not a gap
to fill.

### Overlays stay in their window

A document knows nothing of monitors. Every overlay is laid out within the
window it was opened in (less any on-screen keyboard): `Center` and `Fill`
take that area, anchored placements are kept inside it, and a `Center` overlay
is never larger than its window. Where a program shows one window per monitor
(be-host's login session), a dialog stays on its monitor.
`shown_in` moves a non-window overlay into another of the document's windows
(`Document::window_of` counts it there). `use_viewport_size()` is the size of
the window the caller is built in, which is what makes a `Dialog` a sheet in a
narrow app region. The exception is a window with a layer space, below.

## Content and lifetime

An `Overlay`'s content is built on open and removed on close, like `Show`: a
closed one costs only its overlay node (an `Anchored` one, such as a menu or
tooltip, not even that) and nothing in it is focusable, hit, or described. Open
or closed it takes no place where it is built, and no spacing in a `List`, so an
overlay can stand anywhere among the rows it is about. A component that shows in
one of several layers (`Dialog`'s window and sheet) holds them in the base
`Overlays`, which takes none either. Every overlay component (`Modal`,
`Anchored` and the popups on it, `Dialog`, `DockDialog`) builds its body fresh
on each open, so it never shows values left over from the last one. A caller
that wants its content kept, with its state, while closed wraps its own body in
a `Kept` with a `KeepAlive` around the overlay: what the `Kept` builds on first
open is kept, paused, while closed, and reads the overlay's context (its
presence) as the rest of the content does: wrap the body in a `Kept` to keep a
draft across closes (beui-demo's Filters popover). Content can be built more
than once, so it is an `Fn`. State the rest of a component reads (which rows a
select's search hides) belongs outside the content, derived from data, since the
content's nodes may not exist.

The base `Overlay` shows its content exactly while `open` holds. An animated
close belongs to unstyled's overlay, not its owner: the content calls
`use_overlay_presence()` and hands `linger_while` a memo that stays true until
its exit finishes, with its panel. The overlay keeps the base one open until
then and names the panel its `shuts_out`, which makes the layer `Inert` (still
dimming) but for the panel, which swallows presses, so
none reaches what it hides, and one beside it goes to what is there. The owner
just writes `open` false. `ModalSheet` leaves this way; a `Modal` and a `Window`
show and go at once, with no motion of their own.

Whatever an overlay is opened from can hear whether any is open beneath it:
provide an `OverlaysWithin` and read `any()`. Every unstyled `Overlay` and
`Window` built under it counts while it is open and not `Inert` (a base one never
counts), and stops counting when it closes or
goes away with its opener. One made inside another's reach counts as one
open overlay in it while any of its own is open, so they nest. A dock bar's hidden band stays out this way while a
menu or panel from the bar is up (projects/be3/guides/beui/docking.md, hidden bands).

## Policies

The base `Overlay` takes three mechanisms, which say nothing about why:

- `inert_below` (`InertBelow`): what it shuts out beneath it while open.
  `Everything` (default): a press anywhere outside goes no further and nothing
  beneath is hovered. `Owner`: only the node it hangs from (focus can't enter
  it, a press there goes no further, assistive technology skips it).
  `Nothing`: everything around stays live.
- `takes_input` (default true): false for a layer that only shows, which the
  pointer passes through and which reports nothing.
- `contains_focus` (default true): keeps Tab inside and makes the layer a key
  boundary (projects/be3/guides/beui_keyboard.md). It may change while the layer is open:
  the layer then still gives the focus back to what it held before it opened.
  A blocking layer that doesn't contain focus (the touch selection's
  Copy/Paste menu) leaves focus in the field beneath.

Each core turns the two first into a layer kind (`LayerKind::of`). A layer that
shuts out everything and draws a scrim is also
modal to assistive technology (`Layer::modal`, `Document::inert`): what it
covers is hidden, actions aimed into it are refused, and an `Embed` beneath
hears `EmbedSlot::on_inert` so its host leaves that app out of its description.
A menu has no scrim, so it isn't modal to assistive technology.

A scrim is a `Backdrop { color, radius }` the caller places in the overlay's
content, around its panel. It marks the overlay's scrim rather than being a
subtree of its own: the core keeps the scrim's node and lays it beneath the
content over what the layer makes inert (the window, or the node it hangs
from), counts it in the layer's covers for presses and embeds, and makes the layer
modal to assistive technology, clear or not (a theme may dim nothing). A layer that escapes its window doesn't paint its scrim:
`EscapedLayer::scrim` tells the host the rect (all of the layer space for a layer on an edge, else the
window) and colour to fill beneath the layer, over what others show. No component draws one of its own: the face of a `Modal`, `Dialog`,
`ModalSheet` or `Window` places it, always as a `Backdrop` (the styled one names a `Scrim` and
a `Radius`; Modals and dialogs).

Components name a layer by its role with unstyled's `LayerPolicy`, which
`unstyled::Overlay` maps onto those mechanisms and which the layer stack uses
to decide dismissal:

- `BlocksAll` (default; menus, selects, dialogs): a press outside asks it to
  close.
- `Pass` (windows, toasts, popovers): everything around stays live.
- `BlocksParent`: modal to the node it hangs from alone; a press there asks it
  to close. A modal `DockDialog` is one.
- `Inert` (tooltips, drag previews): takes no input and is never dismissed.

Menus, dialogs and popovers contain focus; windows don't, unless they `block`
their owner (a modal `DockDialog`).

Which layers the pointer can reach is one rule, `Layers::reachable`, shared by
hit testing and by forwarding input to a forwarding catcher (an app's region, a
Wayland window). A forwarding catcher beneath a blocking layer loses any
captured press.

## Dismissing

The cores keep mechanisms and report; unstyled decides
(projects/be3/decisions/beui_behaviour_lives_in_unstyled_components.md). A bare core, with
nothing from unstyled registered, dismisses nothing: no Escape, back or press
outside closes anything.

**What a core reports.** The base `Overlay` given `on_escape` hears Escape
while the focus is in it and says whether it took it. Natively an Escape whose
layer has no `on_escape` returns false and goes on to the window's listeners,
not to the layer it was opened from: only a listener sends Escape up the chain.
Given
`on_press_outside`, it hears each press that fell outside it, with whether the
press went on to its `trigger`; given `on_closed_with_parent`, it hears that it
closed because the layer it hangs from closed. The document's layer listener
(`beui::layers::set_layer_listener`) hears back, every phase of a gesture, and
Escape while the focus is in no layer; `set_wants_back` says whether back is
taken (`WindowRequests::handles_back`: Android's `setBackHandled`, the
browser's history entry). Facts to decide over: `open_layers` (bottom to top,
with parents and each one's `inert_below` and `takes_input`), `layer_containing`
and `node_shown`, and `revision()`, which changes each time a layer opens,
closes, is raised or changes how it stacks or blocks, so a listener follows the
layers without polling. Kept-alive content showing or hiding changes no layer:
what was made in it follows `kept_shown()`. On HTML a modal dialog's
`cancel` is such an Escape, its default prevented.

**What decides.** `unstyled::Overlay` is the base `Overlay` registered with the
document's layer stack (`unstyled::layer_stack`), which installs itself as the
listener the first time anything registers. A `Window` registers itself and
takes `on_dismiss` as `Overlay` does: while it `blocks` it is modal to its
owner alone when it has one, to everything when it has none, and it passes
input otherwise. Anything else registers with `use_layer`. Closing is
requested, not done: `on_dismiss` is called with a `Dismiss` reason and the owner closes the
overlay by writing `open` false, or doesn't (a modal `DockDialog` pressed on
its parent flashes instead). Without `on_dismiss`, or with `dismissable` false,
a layer can't be dismissed, and one on its way out is passed over. Each request goes to one
layer, as `unstyled::layer_policy::targets` says, the same on both cores:

- Escape nothing on the focus path took: the nearest dismissable layer from the
  one holding the focus outwards through the layers each was opened from, or
  with the focus in no layer, from the topmost layer that may close or is modal,
  passing over one that only passes input around it and never closes (a toast
  stack, a floating panel).
- Back (Android's gesture, the Back key or mouse button): the topmost layer
  with an enabled `on_back` handler or an `on_dismiss`, stopping at the first
  layer that blocks everything; the root's handlers come last. Within a layer,
  a step back (`steps_back`) counts for back alone. In a top-level window beside the
  main one (platforms.md) it reaches only what is in that window, and what nothing there
  takes the system does, which closes the window.
- A press outside: every layer it is outside of, top down, until it lands in
  one or one that blocks everything shuts it out; then up the chain of blocking
  layers that one is nested in, so a press outside a submenu closes the whole
  menu. A blocking layer still lets the pointer reach the blocking layers it is
  nested in, so a menu's rows stay pressable under its submenu. A mouse asks on
  press, a finger on tap, so a scroll starting outside leaves it open.
- A press that goes on to the `trigger` of a layer is left to that trigger, so
  a `Button`'s menu or a `Select` closes on a second click instead of reopening.
  Every component whose button opens an overlay names the button as `trigger`
  and toggles on click. A root closes its apps' anchored views by the same rule
  (be-sdk-app-host's `anchored::dismissed_by_press`, which be-sdk-root runs on a press).

Within the layer, the request goes first to the most recently made enabled
`unstyled::on_back` handler whose component is shown (not hidden kept-alive
content), and to `on_dismiss` only when there is none, so Escape, back and a
press outside all play the same slide-away. `unstyled::dismiss_layer` asks a
layer to close as a press outside would, and `unstyled::escape_layer` says
which layer Escape would close now. A layer closed because its parent closed
is told afterwards (`Dismiss::WithParent`). The owner writing `open` false
(`Document::close_overlay`) runs nothing, so a prompt whose dismiss means
"cancel" needs no guard against its own Keep button.

### Back and `BackSlide`

`unstyled::on_back(enabled, handler)` is a hook like `on_key` that only routes:
the handler hears every phase of the back gesture, or `BackGesture::Invoked`
alone for a key, Escape or press outside. All of a gesture goes to the handler
its start went to, whatever comes to take back as it moves, and one another
start overtakes ends as cancelled; be-sdk-root's `hand_back` holds to the same
among the apps. A control that goes a step back within its layer declares it
with `unstyled::steps_back(enabled, step)`, as the styled `BackButton` (every
back button outside a `BackSlide`) and a sheet menu's back row do: back takes
the step, while Escape, a press outside and an ask to close pass it by and close
the layer. `unstyled::BackSlide` supplies the
motion, as the stacked dock's tabs use it, both ways: `BackSlideApi::arrive` slides in a page opened
over the one back goes to, and `go_back` takes it away as the system's back does, for a button. It
hands `behind` how much of the page back goes to is still covered, which its face shades it by, and
the styled one paints the moving page opaque to the edges its window lets it run to while it moves,
so a page needs no background of its own. Its leading edge, and that of a stacked dock's page, is
styled `PageEdge`: a line on e-paper, and else the edge of a slab of glass where the host draws glass (`GlassLook::only`), 2 points
of the page and its side beyond it, listed over what the page places; on a panel, whose own glass shows there, it has no
glass edge. What the page is painted with is the `Ground` around it. The unstyled one also hands
`on_slide` each step as a `PageMove`, for a bar that stays still over both. Within a layer it is a step, as `steps_back` is. `BackSlideApi::swipe` drives
the same motion to the page on either side (`beside`, `has_beside`, `on_beside`), the two going together.
A back gesture let
go to go back does so even where its page is no longer shown by the time it slid
away (a press on the page beneath), and one begun while a page called off is
still returning catches that page (`on_hold`, which the root's dock tells
be-sdk-root, whose apps beneath may go back too). Another back begun while a page
slides off ends that slide at once and is given to what takes back then, so two
quick backs go two levels. Whether back is taken is worked out
again whenever a layer or handler changes, and once more after the next input
pass, when what registered has been built.

On the HTML core back is the browser's, reported as `BackGesture::Invoked`
alone (projects/be3/crates/beui-core-html/src/back.rs). While back is taken, the page holds
one history entry of its own, which the back button and Android's back pop. A
page reloaded onto its entry clears the marker in place with `replaceState`:
the entry below belongs to the document that is gone, so going back to it would
load the page again, and a fresh entry is pushed if something wants one.

History is brought in step once on a frame after whether back is taken changed.
When it no longer is, the page takes its entry back with one `history.back()`,
and the next popstate, whatever it was, ends that retraction. A push waits
until then, and is skipped if the page is still on its own entry. If that
popstate never comes (a `back` that did nothing, a dropped traversal) nothing
is pushed and back leaves the page, rather than the page polling for it.
Browsers skip an entry made without a user activation, so a page may get one
back per activation before back leaves it. It is not a `CloseWatcher`, which
would also take Esc from the layers' own Escape reports.

## Focus and layers

Every layer gives focus back when it closes, however it closes, at once though it is
still on its way out. It remembers
the node focused when it opened (or the last focused outside it since) and
refocuses it if it still exists and focus is inside the layer, or nowhere and
the layer traps. A close that moved focus outside deliberately keeps it there.
Components rely on this instead of refocusing their triggers; a forwarding
catcher gets the keyboard back the same way.

What a layer remembers is a focus scope; the document keeps one stack of them
(`focus_scope.rs`), which only layers push. A non-trapping layer (toasts) also
gives focus back when its focused part is removed while it stays open.

Focus requested beneath the topmost trapping layer never lands, so nothing
beneath hears it. It is remembered until the next input event: if the layer
closes first, focus goes there instead of to what the layer remembered, so a
dialog's button can close the dialog and focus something outside in either
order.

## The lock screen

A root guest's lock screen is a layer of its own over every other, toasts
hidden, which takes the focus once drawn while the root intercepts none of its
own keys; the
lock and the password check are its host's (`be3:root`'s `host.lock` and
`host.unlock`; projects/be3/guides/apps/runtime.md, The root guest).

## Modals and dialogs

A dialog is a `Window` (projects/be3/guides/beui/docking.md, Windows and window hosts) that
points at its anchor or is centred on its frame and blocks it (a window of its
own where a host opens windows, with no beak), or a
`ModalSheet` on a phone, an overlay on the bottom edge whose scrim fades as it
rises. Each is one `Material::Panel`, which says so (`Ground::Panel`), so its text is held to be read on glass, and a card
in it is a plain `Frame`. What opens from a panel, such as a select's list in a dialog, is a panel too but always
filled, as glass over it would cut away its text; a submenu, which lies beside its menu, is as that is, and filled where the window has no room there and it covers its menu's rows; where the panel is glass a dialog has no beak, which a pane can't have. `unstyled::Modal` is only what is not a window and must never move or be
covered: an overlay over its whole window, on the scrim its content places, which
`Fullscreen` uses. be-host's other host-level
dialogs (reauthentication, onboarding, adding a device) are centred `Dialog`s,
windows that block the host window and are never moved. Escape, back and
the scrim ask the owner at once
([decision](../../decisions/beui_modal_asks_before_it_slides_away.md)), and a
window or modal the owner closes is gone that frame. Only a `ModalSheet` moves,
sliding down out of sight, and one a finger lets go to slide out asks its owner
only once it is there.

A dialog's buttons are data
([decision](../../decisions/beui_dialog_actions_are_data_with_roles.md)):
`actions` is a list of `DialogAction`s with an `ActionRole`, and the dialog
places, orders, focuses and binds them (`unstyled::DialogContent`, painted by
`styled::DialogBody`). Cancel, Escape, back, the scrim and the close button all
run the dialog's `on_dismiss`, said once, and only `open` going false closes it,
so nothing in a dialog handles Escape itself. A dialog given
`dismiss_on_outside_press=false` stays on a press on its scrim: one showing a
secret it cannot show again (an agent's credentials, a contact link) sets it
while the secret shows, so a stray press does not lose it, while its close
button and Escape, which are meant, still close it. A confirmation inside a
dialog is an alert of its own opened over it.

An `unstyled::Dialog` holds its `body` and hands its face a `DialogHandle` for each form it
opens in, as an anchored popup does (`sheet`, `shown`, `close`), which places the body in a card on a
`Backdrop` or in a `ModalSheet`. The body is a `DialogContent`, the dialog node, holding the
actions, with a `DialogTitle` and `DialogDescription`s that name and describe it: say an alert's
question, and any message about the dialog as a whole, with `styled::DialogMessage`. A `Window` that
`blocks` shows the scrim of the `Backdrop` around its content over what it covers while it is an
overlay, and over its owner, in the owner's window, while it is a window of its own; `dims=false`
(a dialog pointing at its control) leaves that bright.

A dialog is `DialogSize::Small` or `Large`, which decides its width as well as how it presents,
and takes no width. `styled::Dialog` is `DialogFrame` (outer part) plus `DialogBody` (title row,
scrolling content, pinned footer); `DialogFrame` alone presents a body of the
caller's own. It is the one place that presents a dialog by its kind
(projects/be3/decisions/dialogs_are_presented_by_kind.md), in one `Window`: an alert
centred with a scrim (`WindowAnchor::Centre`), a small form beside its control
(`WindowAnchor::Node`) or rect with a beak, or at the top of its window when
neither shows (`Top`), a large one centred on its frame; or a `ModalSheet` (a
narrow window, below 400 points, or one a finger opened). The command
palette is a blocking window at the top centre. Which anchor to pass:

- A small form about one control: `DialogAnchor::Control` of that control
  (database's Filter button). From a menu row, a `MenuItem` is no node: fill a
  `NodeRef` with `focused_node()` in the row's `on_click` (file-tree's
  Inspect). From a point on a canvas: `Control` of an empty `Frame` in a
  `CanvasItem` there.
- From an action run by the tab's menu, the palette or a shortcut:
  `Rect(use_frame_anchor().get())`, so it points at its tab (canvas Export).
  `use_frame_anchor` is where the window's frame shows to the user;
  be-sdk-beui provides the editor's tab, or `None` when nothing of it shows.
- A large form, a list or an embedded editor: `DialogSize::Large`, with the frame anchor
  when it belongs to a frame (be-sdk-shell's Share); host-drawn ones with no
  frame (be-host's Members) pass none and stay centred.
- Alerts and program-level modals pass no anchor.

`DialogFrame` is only for a body another document draws (be-sdk-shell's artifact
settings and Export, around the app's child), and `DialogBody` alone only for
what is shown in such a frame.

A root guest's dialog is a layer of its own over the rest. be-root's is a
surface the window's size whose document shows the dialog as be-host's own
does, a `Dialog` (beui's card over its scrim, or a sheet in a narrow
window, which Escape and a press on the scrim dismiss);
its layer takes every press and the focus
(projects/be3/decisions/a_roots_dialog_is_beuis_dialog_on_a_window_sized_surface.md). Once drawn the dialog
takes the focus (`Embedding::focus`), and closing gives it back to the layer
that had it, or to none if that layer went meanwhile. With the focus in it,
Escape is its document's, bubbling from the focus so a popup inside takes it
first; while it is open and the focus is elsewhere, the root intercepts Escape
(`Embedding::intercept`) and closes it. Its
field's input method area is the one the root hands its host
(`BeuiSurface::ime`).

As any layer that captures presses comes over others, what those hold ends: their keys are let
go, their pointers cancelled and a touchpad's gesture ended (`Router::let_go`), and the keyboard
one of them asks for meanwhile is its own once that layer goes (`Windows::keyed`).

## Toasts and `Floating`

`unstyled::Toasts` is a `Pass` overlay at an `Inside*` edge with a live region;
`styled::Toasts` takes any anchor and lies in the middle of its foot, newest at the
bottom: one line at least `Size::Touch` high and as wide as its text, with one action
beside it (more go in a line beneath) and its X. Given a corner (the desktop's stack of
the programs' notifications, above its bar) its cards have one width. It is at
`LayerLevel::Latest`: each toast that comes raises the stack over what is open. A root
guest shows the host's notices as toasts on a surface of its own over everything, whose
layer is hit only where the document's overlays are (`Document::overlay_rects`, through
be-sdk-beui-root's `BeuiSurface::overlay_area`; projects/be3/guides/apps/runtime.md, Apps
in a root).
A press beside the toasts of a stack goes to what is beneath: each card is a `ToastPiece`,
and an overlay given `pieces` takes presses, hovers and the wheel only where one of them
is (`Document::set_overlay_pieces`; the HTML core does it with `pointer-events`).
Notices never lie over what a person uses at the window's foot. A node that says so with
`keep_clear(node, KeptClear::Control)` (every bar of a dock, the buttons of a `DialogFooter`,
a chat's field, a toast of a page's own) is in `Document::kept_clear`, which each view's frame
tells its root (`FrameReport::kept_clear`, `Embedding::kept_clear`), and be-root lifts its stack
over those in its way (`foot.rs`). Mark a control of yours that stays at the foot of a page and
is in no bar. `KeptClear::HostCovers` is the other direction: what the host says it lays over the
page, which revealing keeps clear of and the host isn't told again.
A toast is never wider than its anchor's part of the window, on either core
(`Placement::inside`: native measures an `Inside*` overlay in that room, the
HTML core holds it there with `max-width`), so on a narrow window it narrows
and its text wraps rather than running past the window's edge.
Its time (`TOAST_DURATION`) stands still while the pointer or the focus is in the stack, and
begins again after.
Each toast slides in over its `edge`, at a corner from its side, as `provide_settle` says, and is
dragged back that way by a finger (`gestures::scroll_drag`) or the mouse; let go past
`TOAST_SWIPE_SHARE` of its size or faster than `TOAST_SWIPE_SPEED`, it flies off at the speed it
was let go at, otherwise it springs back from that speed. Its dismiss button and its time running
out send it off from rest; while it is held, they send it off once it is let go,
whichever way. `on_dismiss` hears it once it is off, and one its owner keeps
after that collapses. A toast its owner takes out of `toasts` (after
`on_action`, or to hide them all) slides off the same way, kept in place in
the stack until it is off. From when it is dismissed or taken away it is read out no more, though it is still painted: a
test settles (or pauses a stopped clock) after a toast is dismissed or taken away before it
paints, and before it presses one that has just come in.
A toast its owner changes under the same `id` changes in place, and its time begins again.

A stack given no `on_dismiss` asks something: its toasts' own buttons are the only way out, so
they have no X and are not swiped, and the last button, the one that does what is asked about,
looks primary. A toast its owner changes as its time runs out comes back; one a person sent off
does not.

`unstyled::Floating` pins a child
to the top or bottom edge of another node, taking no space (`styled::CollectionTree`'s
reveal button).

## Collections

`Collection` (unstyled and styled) is items named by keys: it does the selecting, renaming,
menus, pastes, dragging and opening, and lays out nothing. In it goes an arrangement, which says
which keys are shown, how they are laid out and what the arrow keys do. Everything else is the
collection's, so a program that changes the arrangement (the files pane's tree and icons, the demo's)
puts one `Collection` around a `Dynamic` and keeps what was selected.

- `CollectionTree`: rows indented by their `depth` (a function of the key), Up and Down along them, Left and Right to
  collapse and expand (`on_expand`). Choosing a row never expands, collapses or scrolls anything;
  given `ancestors`, it offers a button that shows a current item scrolled away or collapsed, and
  reports `on_reveal` for the caller to expand. The styled one's `size` is a `TreeSize`: compact,
  comfortable, whose taller rows touch, or `Pictured`, tall enough for a picture and two lines. Left out it goes by the main pointer; what a row shows asks
  `use_tree_size()`, never the pointer.
- `CollectionGrid`: tiles in rows that wrap, Left and Right along them, Up and Down to the nearest
  tile of the row above or below as they wrapped (measured, so tiles of any width), a list box to
  assistive technology. `container` is the item whose children the tiles are, for what is dropped
  among them. The styled one's tiles are outlined cards that fill the width. It takes a `TileSize`, which
  also sizes the picture its `leading` shows.
- `CollectionList`: rows along a `direction`, down a column or side by side (a strip of slides, which
  Left and Right walk), none beneath another. Styled's rows measure as an `ActionRow` does and show the
  item's label over its description unless given `content`, and a button for its menu; it has no
  `Scroll`, so lists under headings go in one scroll, each a `Collection` with the same `current` (the demo's
  catalogue). Given an `item_size`, about how tall a row is, it builds only the rows in view (a
  board's columns). `cards=true` lays each row on a fill of its own (a board's cards).
- Styled's `CollectionTable`: the cells of a table its children lay out, a `CollectionCell` for each
  key, walked as a grid's tiles are. It places the cells wherever they go in the rows, so a table may
  have headings and empty places (a game's moves). A cell shows its label alone; the item's
  `description` says its row and column to a screen reader. Nothing is dropped among them.
- Styled's `CollectionGroups`: another face of `CollectionTree`, rows under headers. Its items
  that are a `heading` are headers, drawn by `header` over the whole width, and the rest rows as `CollectionList`
  shows them; it builds only the rows in view (the database's list).

In unstyled, an arrangement's face lays out a `CollectionEntry` for each key, and an entry's face
places its parts, which find it through context: a `CollectionEntryArea` where a press selects, a
`CollectionTreeToggle`, a `CollectionEntryRename` while its handle reads `editing`, and a
`CollectionEntryMenuButton`. The rename's face is given what a `NameField` takes, the field something
is named in where its name stands (a dock's tab and a table's cell as well): it opens with all of it
selected, or behind what was typed already (`select=false`), and tells once how it was left (`NameEnd`:
Enter, the keyboard gone elsewhere, or Escape), and the caller takes it away. An arrangement too long to build whole is laid out in a `VirtualList`
given its handle's `entries` and, as its `node_ref`, `virtual_list`: a row that left the view
is handed on to another entry, so an entry's face reads its handle's `key`, a `Memo`, as a signal
(only a heading and an entry, or one with a menu and one without, are built apart), and the focus sent to a row not built, or
`CollectionApi::reveal`, scrolls to it. `CollectionReveal` goes after a tree. Styled's arrangements are given
`leading` and `content` for an entry, each called with its `CollectionEntryHandle`. A tree's rows
end in a button for the entry's menu; elsewhere `content` places a `CollectionEntryMenuButton`
where it wants one (the filmstrip's, on the slide's name line).

A collection behaves one way, whatever its arrangement:

- A click, Space and Enter select an item alone and open it (`on_open`).
- A middle click and Ctrl+Enter open an item `beside` what is shown and select nothing, and a
  middle click leaves the keyboard where it was.
- The arrows, Home, End and typing move the focus alone.
- An item that is `disabled` is muted and never selected, and the keyboard, presses, pastes, drags
  and a selection of all or of a range pass it by. Its chevron still shows what is beneath it, and
  its menu opens, so give it one (`menu`) only for what can be done with it.

One given `on_select` selects several, which is all that tells it to. Its selection is the caller's,
who gives it as `selected`: `on_select` only asks for another, when a person selects, with the entries
shown first and in their order. What is selected and has no entry shown (a layer that is folded away)
stays so while others are put in or taken out, is counted, and is dragged along; a caller that wants
none of that leaves it out of `selected`, as the file tree does. Any other picks one item, and
in it a click with Ctrl (Command) opens an item beside, as a middle click does, and Shift changes
nothing. Where several are selected, none of these opens anything:

- A click with Ctrl and Ctrl+Space put an item in what is selected or take it out.
- A click with Shift selects from the item last chosen or put in, while that is still selected, up to it (with Ctrl too, adding to what is
  selected), and Shift with a key that moves the focus selects as far as it went.
- Ctrl+A selects every item shown.
- An item that is a `heading` over others is never one of several: all of these pass it by, and a
  finger held on it opens its menu.
- A finger held on an item selects it, and taps then put items in or take them out, while
  a `CollectionSelection` (styled's `Collection` places it, a bar beneath the arrangement) says how
  many there are, selects all and has their menu, which is the `menu` of the first of them. "Select",
  first in an item's menu unless a mouse or a key opened it (`keys_at_hand`), starts the same. It ends with its close
  button, Escape, back, nothing being selected any more, or a drag that dropped them somewhere, which leaves
  what is selected as it is. A caller that has something else selected then, or ends it for a reason of its
  own, as the file tree does both, holds the signal that says so and passes it as `selecting`. The bar is beneath all that the `Collection` holds, so a `Scroll`
  goes in the collection, not around it, or the bar is at the scroll's far end.

`on_open` is given a `CollectionOpen`: the key, whether it is to open `beside`, and how many
`clicks` it was, two for a double click (whose first asked too) and none for Enter, by which the link picker takes the item it
selects on one. `current` is the item that is open, which is not the selection: where one item is
picked it is what gets picked when it changes, Shift selects on from it, and an entry that is current
and not selected shows it apart. An item's `menu` is an `ItemMenu`, which
builds its items as it opens. `label` names the collection to a screen reader. F2 asks to rename (`on_edit`), leaving the field keeps the name, and Escape and back do not. The file tree
and the beui inspector are the full examples.

The collection takes the clipboard formats `pastes` names for the focused item's key and
reports a paste as `on_paste` with that key: one paste listener on it, which a
paste reaches along the focus path (projects/be3/guides/beui/platforms.md, Clipboard and paste).
A menu's Paste calls `CollectionApi::focus` on its item before `request_paste`, as
the file tree's does.

A collection's focus is a `Roving` (projects/be3/guides/beui/components.md, "Composites"). The calendar
and the treemap keep their own arrows: a calendar steps through dates
(paging months), and a treemap moves to the nearest of the rectangles it lays out
itself, neither of which is a list of keys that wraps.

A collection drags on the board (projects/be3/guides/beui/components.md, "Drag and drop"). `drag` gives
what the items of some keys lift, a `Carry`, floating as the entry pressed: all that is selected
when the drag begins on a selected entry, else that entry alone, which is then what is selected where several can be. `drops` lists what lands in it, a
`RowDrops::new(allows, commit)` for each type of payload: an item goes into a row
(`RowDrop::Into`) over its middle, which outlines it, or beside it (`RowDrop::Among { parent,
after }`, the shape of be-block-model's `Anchor`; `parent` is a grid's `container`) near its start and end, or up to its middle where the row takes
no drop into it. The entries part where it would go among them, and `commit` moves it there at
once, so the gap closes with it in it; where nothing comes of it within a second, it closes empty. `allows` is given
what is carried once, as it is lifted, and answers what turns down a place that would change
nothing, which it asks of each place the pointer comes to: work out there what is the same for
every place. All of the collection takes what is carried over it, and nothing beside it does: past
the last entry is the last place, and an empty one has a first place, which its face holds `room`
open for. One that may sort its entries gives `RowDrops::placed(places, commit)`, which says as an
item is lifted whether it goes where it is pointed (`RowPlaces::pointed`, what `new` is, which may also answer another
place for one: into a folder, for among children it keeps no order of) or to the one
place the sort has for it, wherever over the collection it is (`RowPlaces::sorted`). Entries that
change under a carry give it its place anew. `CollectionApi::over` is the place there of what is
carried: a board outlines a column that has one, a page itself once it goes into that, and the note
beneath what is carried (`Carry::noted`) says what a release would do. A finger lifts an entry by holding it,
or where that opens its `menu` or selects it, by dragging it across the way the entries scroll;
along it, the finger scrolls. Where a hold selects, moving on from it lifts all that is selected.

## Claiming presses

`capture_presses` on an `Interactive` around a control wins its presses from a
pressable surface around it (a tab's close cross); a surface with
`leaves_controls` leaves every control inside it its own (a collection's entry). An `Interactive` with `claims` takes every
press in an area while given modifiers are held, or every one of a given button, before `capture_presses` and
outermost first, and the press never reaches a forwarding catcher beneath: that
is how the window manager takes Super+drag from apps and Wayland programs, and a dock the mouse's
back button over a page it goes back from.
`on_press_outside` hears a press outside an `Interactive` at the moment a press
outside asks layers to close (`Document::pressed_outside` does both). An
`Interactive` with `drawing` is a pen canvas a finger can't reach while
`CanvasTouch::Off` ([decision](../../decisions/touch_off_toggle_instead_of_palm_rejection.md)).
An app reports `Document::press_claims` to its host so the host keeps those presses too.

## Layers that escape their window

A window given a layer space
(`Context::windows().set_layer_space(window, Some(LayerSpace { to_host, bounds }))`) lets
its escaping overlays out of its rectangle. `to_host` maps the window's points
to the host's; `bounds` is where layers may go, in host coordinates. Native
be-host, tests and standalone programs never set one. In the app protocol an
escaped layer is an anchored view and a layer space is its view's anchor space;
be-sdk-beui-platform's `escaped.rs` maps one onto the other
(projects/be3/guides/apps/framework.md, Anchored views).

`Placement::escapes()` decides what escapes: the anchored placements, `Center`
and `Edge` (a sheet on an edge of the bounds, as `ModalSheet` uses) do; `Fill`,
`At` (windows) and the `Inside*` placements (toasts, `Floating`) stay. What
escapes is drawn over all that stays, so a layer at `Raised` or higher that
stacks over an escaped one escapes with it (a toast that comes while a sheet is
open), and what is drawn on top is what is pressed. A
`Center` overlay that escapes is still centred on its window. An overlay that
is a window of its own never escapes. A blocking scrim still covers only its
window.

An escaping overlay is laid out at full size in host units, in a zoomed space
whose coordinates are host coordinates, so a menu from a region shown at half
size is as large as any other and flips against `bounds`. Its rects as
`Rects::get`, hit testing and accessibility see them stay in window
coordinates; `Document::escaped_layer_of(node)` gives the layer and its
`to_host`. Hit testing, focus, trapping, Escape and back are unchanged.

What the host gets:

- `Document::escaped_layers()`: an `EscapedLayer` per layer, in layer order,
  each after its parent (submenus nest). A layer that blocks only its parent
  leaves the owner's view live; the document blocks it itself and never asks
  it to close on a press outside. Nor does one that dims (a confirmation): it
  blocks only its own frame, so a press in a sibling frame leaves it open.
- `FrameOutput::escaped`: per layer, that record and a `WindowOutput` painted
  from the layer's top-left in host units, ready for its own surface. The
  layer is left out of its window's painting and rect lists.
- Accessibility: `FrameOutput::window_accessibility_tree` leaves escaped nodes
  out and `escaped_accessibility_tree` describes each layer on its own.
- Input: `Incoming::layer(id, input)` with host positions, which the runner
  maps into the owning window. `Context::windows().dismiss_layer(id)` asks the layer to
  close as a press outside does; it is ignored if that frame's input already
  asked, so a press on a popover's trigger toggles it closed once.

Tests paint a window and its layers together with `Stepped::snapshot_layers`.
