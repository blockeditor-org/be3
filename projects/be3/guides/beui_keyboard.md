# beui focus, keys and input

How input reaches beui controls: the keyboard conventions they follow, the
path a key takes, actions and shortcuts, how embedded editors and Wayland
programs get their input, focus, the input method and touch. The dispatch is
`projects/be3/crates/beui-core/src/interact.rs` and its folder; the input vocabulary (`Key`, `Modifiers`, `KeyChord`, `Input`, IME and
touch events) is in `be-lib-ui-types` and `be-lib-ui-keys`, which the app
protocol shares, so nothing converts between a host's events and an app's.
Keyboard tests run headless: `./scripts/test //projects/be3/crates/beui-host:test` drives
whole documents, and each `beui-*` crate has its own `:test`.

## Control conventions

The styled controls follow the [W3C Authoring Practices
Guide](https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/); each
control's exact keys are in its code and tests. The patterns that span them:

- Buttons and everything pressable activate on the release of Space or Enter;
  Escape or losing focus cancels, as does a drag that pans while Space is held, and key
  repeats do not activate again.
- A group (tabs, radio group, segmented control, collection, treemap,
  calendar grid, time list, dock tab bar) is one Tab stop, at the selected item,
  with arrows inside it; the composites among them build their items as
  `CompositeEntry`s on one `unstyled::Roving` (projects/be3/guides/beui/components.md,
  Controls), whose `navigate` takes their arrows, Home, End and pages. Selecting programmatically moves the stop, and moves the
  focus only if the group already has it.
- In a collection Ctrl+Enter (Command+Enter), as a middle click, opens the item beside what is
  shown. In one that selects several, Shift with a key that moves the focus selects as far as it
  went, Ctrl+Space adds the item or takes it out and Ctrl+A selects them all (projects/be3/guides/beui/overlays.md, "Collections").
- A grid of cells (`DataGrid`) is one Tab stop too, with a spreadsheet's keys, all in
  `beui-components-unstyled`'s `data_grid/keys.rs`: the arrows go over the cells, with Ctrl to the
  end of what is filled and with Shift selecting; Ctrl+Space and Shift+Space select a column or a
  row; typing goes into the cell over what it held, F2 into what it holds, and Enter, Tab and, over
  what it held, the arrows go on to another cell. Enter goes down, typing or not, to the column the
  Tabs before it began in. Ctrl+D and Ctrl+R copy the first cells selected down or across, and
  Ctrl+Shift+D goes on with a series over the blank ones. Alt+Down opens the column's menu,
  Shift+F10 the cells'. While a formula is typed (`GridFormulas`), Up and Down go over the names suggested, and Tab, or Enter after
  them, takes one; otherwise both do what they do in any cell. Tab leaves the grid unless a cell is typed in. In a database's, Ctrl+B and
  Ctrl+I make the cells selected bold or italic.
- A toolbar or dock bar keeps every control a Tab stop and adds arrow focus
  (`unstyled::Toolbar`); a control that uses the arrows, such as a
  text input, keeps them.
- A scroll area is a Tab stop only while it overflows and nothing inside it
  is one (`yields_tab_stop`). It takes its scrolling keys only while it can
  scroll that way, so they bubble to the next area out, as nested boxes do in
  a browser.
- A sheet's handle, a Tab stop only when the sheet has more than one stop and
  never focused by a press, settles the sheet on the next stop up or down with
  Up and Down, taking both keys even at the end stop, so they never scroll what
  holds the sheet; a key never closes it (Escape does).
- A single-line text input with no `on_submit` leaves Enter to what is around
  it: a dialog runs its confirm action on an Enter nothing took, unless that
  action is disabled or destructive. A multiline area takes Tab to indent (an
  item of a list with what is nested under it); Escape then Tab leaves it.
- In a multiline text area Up and Down move through the rows on screen, so a
  wrapped line takes one press per row, keeping the column they started from
  (projects/be3/guides/beui/text.md, Text areas); Home and End go to the source line's ends,
  and Ctrl+Home and Ctrl+End to the document's (`CursorLeftRightStop::Document`).
  Alt+Left and Alt+Right go by word. Elsewhere Ctrl+Left and Ctrl+Right go by
  word too and Ctrl+Up and Ctrl+Down by row; on Apple's systems Cmd+Left and
  Cmd+Right go to the line's ends and Cmd+Up and Cmd+Down to the document's
  (`text_area::keys::caret_key`; the hex view follows it). Shift extends the
  selection with any of them. Backspace and Delete take a word with Alt, and
  with Ctrl elsewhere; Cmd takes the rest of the line (`delete_stop`).
- A drag source (`DragSource`; projects/be3/guides/beui/components.md, Carries and drop sites), with the
  focus on it or within it (a dock tab's row, a `Reorder` row holding a
  button), moves one place with Ctrl+Shift and an arrow, lifted, stepped and dropped at
  once, and offers Move in the command palette while it has the focus and can lift
  (`DragSource::can_lift`: a canvas with nothing selected offers none), which starts a keyboard carry. A source that does not also activate (a drag handle,
  a row with no action) lifts that carry on Space too, and on Enter where its own
  keys don't take Enter; one that activates (a
  tab, a row button) keeps Space and Enter for activating
  ([decision](../decisions/beui_activating_drag_sources_keep_their_keys.md)).
  While the keyboard holds it, the arrows step to the nearest place that way,
  Space or Enter drops it there and Escape or Tab puts it down, keeping the
  focus; the source hears these before the node within it that has the focus.
  A dock tab steps between its bar's places and the dock's ("right of Files",
  "with Files"). A control's thumb (a slider's, a scrollbar's) lifts by no keys
  (`DragSource::lifts_by_keys(false)`): its own keys step it.
- The context menu opens on Shift+F10 or the Menu key with the focus in its
  `ContextMenu` or on the control it is part of; Escape closes one level.
- Typing letters in a collection or a menu (each submenu on its own)
  moves to the next enabled item whose label starts with them, through the one
  `unstyled::typeahead::Typeahead` (`Roving::typeahead` for a composite): letters typed within a second add to the
  search, and one letter typed again steps through the items it starts.
- The inspector is a document of its own; Ctrl+Shift+F moves the focus into
  it and back.

## How a key travels

Every press, repeat and release takes one trip along the focus path, like a
DOM event: from the host, through the window, down the tree from the root to
the focused node (the target), and back up. With nothing focused, the target is
the topmost focus-trapping layer, or the root, and every listener in that layer
hears the key. Listeners sit at positions (`KeyAt`):

- `Host` and `Window`, above the tree, on every path. Listeners and actions
  registered inside a hosted `Window` hear only that window's keys.
- `Root` and `Node(node_ref)`, on the path only while the focus is inside them.
- `Control(node_ref)`: a `Node` that also hears keys while the focus is on the
  control it is part of (the nearest focusable above it), so a wrapper inside
  a control's face, such as `ContextMenu` in a tree row, answers for it.

Each listens in the capture phase (down, before the target) or bubble phase
(up, after it): `on_key(at, phase, handler)`. The first to answer `true` ends
the trip. A listener at the focused node itself is in both phases, which is how
a compound control steers keys before its inner control handles them: the
select and command palette capture the arrows on their search box.

The document's own keys are listeners too (`builtin` in interact.rs), in a
fixed order: the first host
capture listener ends autoscroll (taking Escape); the last window capture
listener is F6/Shift+F6, moving focus between forwarding catchers; the first
window bubble listener closes the innermost dismissable layer on Escape; the
last host bubble listener is Tab, Escape (cancelling a held activation) and
Back. So a window listener for Escape hears it only when no layer took it, and
one that wants Escape over a program calls `Document::escape_layer` and
`dismiss_overlay` itself (be-host's presentation mode). Ctrl+V asks the host
for a paste after the trip, only if nothing took the key.

Answering a key scrolls the focus into view. A handler that reveals something
else (a `SearchList` row it highlights while the field keeps the focus) registers
with `KeyReveal::Nothing` (the third argument of `on_key`), or the core's reveal of
the focus overrides its own.

**Holding.** Whatever takes a press holds that key: a capture listener gets its
repeats, text and release alone (`phase` `Held`), wherever the focus goes; a
target or bubble listener gets its release while repeats travel again. So the
release of an Escape that closed a menu never reaches the program the focus
returned to. This is the only record of taken keys.

**Boundaries.** A focus-trapping layer (menu, dialog, popover) cuts the tree
outside it from the path, so shortcuts outside a dialog don't hear keys typed
in it; host and window still do. A program (a forwarding catcher with the
focus: an app's view, a Wayland window) is the target and takes every key that
reaches it, so only host and window capture listeners hear its keys; with
`inhibits_shortcuts` it cuts the window too.

A key command is an action registered under an `action_scope`: it runs after the
focused control declines the key, and `.capture()` makes it run before the focused
control instead (the dock's Next tab, which works from a text input in a pane;
projects/be3/guides/beui/docking.md). A plain-letter chord is skipped while text is
being typed. A listener that must see raw presses, held keys or releases is
`on_key(KeyAt::Node(component_node()), KeyPhase::Capture, KeyReveal::Focus, handler)`,
and `on_key(KeyAt::Window, KeyPhase::Capture, KeyReveal::Focus, handler)` is the
window capture listener, handed a `KeyEvent` with the target's kind (typing, program).
`held_modifiers()` is a signal of the modifiers held; hold-and-release shortcuts (a
switcher) are built from these two.

**Modifiers.** The modifier keys arrive as `Key::Shift`/`Ctrl`/`Alt`/`Logo`
presses and releases, but reach only host and window capture listeners and
forwarded views; the tree reads `KeyPress::modifiers` or `held_modifiers()`. A
modifier pressed and released alone is a tap, judged from key events alone
(runners disagree on whether `Event::Modifiers` comes first), offered on the
release as a `KeyInput::Tap` to host and window capture listeners. React to one
with an action on `Chord::tap(Key::Logo)`. Super is `logo`, except on macOS,
where Command acts as Ctrl. A control whose keys differ on Apple's systems
asks `apple_keys()`. `KeyChord::label` names chords for menus, the
palette and screen readers as the platform does: "Ctrl+K" elsewhere, "Cmd+K"
and Option for `alt` on Apple's systems, which a build for them knows and the
web cores learn from the browser when they start (`set_apple_keys`).

**Naming a key.** `Key` is what shortcuts match, and `Key::from_typed` names it
the same on every platform: the ASCII letter or digit the key types under the
person's layout, otherwise the key at that place on a US keyboard. So Ctrl+Z
follows the layout's `z`, a Cyrillic letter is the key it sits on, punctuation
is positional (AZERTY's comma key is `Key::M`), and Shift never changes the
answer (US `!`, AZERTY `&` are `Key::One`). Each runner feeds it the unmodified
character and the physical key (on the web `KeyboardEvent.key` and `code`,
never `keyCode`). `evdev` on a key is its physical place as a Linux evdev code
on every platform, for programs that apply their own layout (Wayland clients);
`None` for an on-screen key.

## Actions and the command palette

A command - button, menu row, shortcut, palette entry - is written once as an
`Action`, and everything offering it is handed the action:

```rust
let group = Action::new("canvas.group", "Group", move || state.run(Group))
    .glyph(ICON_COMPONENT)
    .shortcut(Chord::ctrl(Key::G))
    .enabled(can_group)
    .register();
view! { <Button icon_only=true action={group.clone()} /> <MenuItem action={group} /> }
```

Controls with an `action` prop take its label, glyph, disabled state,
shortcut and `checked`/`radio` state from it, and a menu's row says its `why` while it
is not `enabled`. `register` adds
it to the nearest `ActionScope` until the registering scope goes. An action is
a key listener: `action_scope(&node_ref)` listens in the bubble phase at that
node, so its actions answer only while the focus is inside it, innermost
first; with no scope, at the root. `.capture()` answers before the focused
control. A chord without Ctrl, Alt or Super (and not a media key) never reaches
actions while the target types text or is a program, so typing a letter never
switches a canvas tool. Nor does Alt+Left or Alt+Right in a text with a caret, typed into or only read (`Interactive`'s `caret`), which goes by a word there
(`KeyPress::moves_by_word`), so a capturing action may have them elsewhere, as the dock's Back does.

`.at(KeyAt::Window)` hears what nothing in the tree took, dialogs included, and
the palette lists it everywhere. `.at(KeyAt::Window).capture()` is the opt-in to
take a key from a focused program (the desktop's Super+F and media keys); only
chords with Ctrl, Alt or Super, or media keys, are offered over a program. A
window capture Ctrl chord is so taken from every program, a Wayland window's
own shortcuts included; a key the program should keep is a window capture
`on_key(KeyAt::Window, KeyPhase::Capture, ..)` listener that answers `false` when
`KeyEvent::target.program` says so (be-host's Ctrl+Shift+P opens its palette over app
views but leaves it to a focused Wayland window). With
`inhibits_shortcuts` (a remote desktop, a VM) only `.at(KeyAt::Host).capture()`
actions answer. Under the root, a program window asks for the same with
`WindowRequests::every_key`, which leaves the root its Super+L and Super+Escape
(projects/be3/guides/desktop/wayland.md, Input), the latter taking the keys back until the
window is pressed or given the keyboard again, and Escape while something is carried in the
root's dock, which it puts down.

A document inside a host - an app's - intercepts the same way: the chords of
its enabled capturing host and window actions are
`Document::input().intercepted_keys()`, sent as `WindowRequests::intercepted_keys`. The
host offers them ahead of the focused program and hands a press it takes, with
its repeats and release, back as `Event::InterceptedKey` (taps as
`InterceptedTap`), and keeps sending held modifiers until the chord's are
released, which is how Alt+Tab works over any window. Under a root, every
editor around the focus intercepts (be-sdk-root's `intercept.rs`): the root takes its
chords ahead of the focus while that is on what its children show, any number of
levels deep, and hands them to one of its screens as intercepted keys, which only that
editor's actions answer. Of several that take a chord, the innermost gets it. So the
workspace's Ctrl+K opens the picker from any document in it. While the root's dock or
nothing has the keyboard, the editor its focused tab shows a view of takes its chords, and
those around it. While the focus is on that screen itself or on a surface of the root's
own (its palette, a dialog), the key goes to the focus in order, as if no one had
intercepted it. A program window, and a view with `WindowRequests::clipboard_keys` (a
terminal), keep the chords from the editors around them, and lose only Ctrl+Tab, those with Super and
the media keys. They keep Alt+Left and Alt+Right from the root's dock too, as a text with a caret does (`WindowRequests::caret`). The root's dock takes its other chords from them too (Ctrl+PageDown, Alt+F4), but none
that types, such as Ctrl+W (`Hearer::keeps`). With no view focused at all (the last document
closed), a chord with Ctrl, Alt or Super goes to the session's screen, whose own shortcuts so work, and
Tab goes into the root's dock, which takes the keyboard by it. A document with a focus-trapping layer open reports
`WindowRequests::wants_keyboard` (projects/be3/guides/apps/framework.md, Views), so its host gives an app's view the focus
while its dialog is open.

`styled::CommandPalette` lists the actions live where the focus was when it
opened and puts the focus back before running one. Given
`items={CommandPaletteItems::list(..)}` it searches arbitrary `CommandPaletteItem`s instead,
which is how the root draws its one palette over every app, from the actions its
apps' frames describe (be-root's `guest/palette.rs`; an editor frame opens its own
only in a host that draws none; projects/be3/guides/apps/editor.md, Actions and the palette). A document
publishes its actions outside itself (`DocumentActions::published`, from a
reactive effect over the registry, the focus and each action's label, enabled
and checked state), and runs one asked for by id (`Actions::request_in`, `ctx.actions()`)
whether or not a driver is attached. It, `styled::SearchList` (inline, no
overlay), `styled::SearchResults` and `Select` are built on `unstyled::SearchList`, whose field keeps
the keyboard: Up, Down, Page Up and Page Down move the highlight and Enter chooses it. Left and
Right move it too where the highlighted row has others laid out beside it, and stop at its row's
ends; Up and Down keep the column the walk began in. Once something is typed Left and Right are the
caret's, until Up, Down or the pointer moves the highlight again. Home and End, those keys with
Shift, and all of them while nothing matches are the field's.

A list and a menu have one highlight, in one colour (`highlight`, a hover's), which the pointer and
the keys both move and Enter takes. The pointer moves it only as it moves itself
(`CompositeEntry`'s `on_point`): one that rests lights nothing while the keys walk on, and what it
leaves stays highlighted. The row a submenu is open of stays so while the keyboard is in that. What
is chosen of several is told by its mark, not by a colour. In a menu's sheet a press highlights
nothing.

A menu is described once as
`MenuNode`s; `<MenuNodes nodes />` renders it, and `add_to_menu` adds to the
enclosing `menu_scope()`, which an editor frame opens around its editor's view and
hands its host. A scope, not the document: one document holds every editor an app
shows, and each frame offers only its own editor's commands.

## One input path

An app's view embedded in a document is a forwarding catcher: an `Interactive` with
`on_forward` (and `hit_area` for the points it takes), handed a
`ForwardedInput` of what beui routed to it: pointer events (with `over`, the
catcher under the event, which a drag between Wayland windows needs), `Left`,
`Focus`, `KeyTaken` (a press an action took while it had the focus), and keys,
text, IME and drops. The host keeps no capture, hover or
focus of its own. A program window's input comes from the root's router, which
`beui::Catch` turns into the same `ForwardedInput` for the compositor
(`be_host_wayland::Windows::deliver`), so capture, claims, overlays, focus,
interception and the lock apply to both by one set of rules. Those rules are
`be-lib-input-router`'s `Router`, which beui-core keeps one of per document
(`interact::forward`): a press holds its catcher per pointer and button until it
lifts (a middle press that pans a camera holds none), a held scroll or touchpad
gesture stays with the catcher it began on, a catcher hears `Left` once the
pointer is neither over it nor pressed on it by the mouse or pen, and the focus
is told as it moves. What lies under a point is beui's hit test, handed to the
router as `forward::Catchers`. The same router routes between surfaces over the
layer list's hit test under the root (be-sdk-root's `Windows`;
projects/be3/plans/host_as_platform_adapter.md, Input).
After each layer list, a surface that came or moved under a mouse that rests hears
`PointerRested` and one gone from under it `PointerLeft` (`Router::rest`): only what is hovered
changes, and nothing while a button is held or once a pen or a finger came since.
A key goes to whatever has the keyboard when it is routed: no host holds keys
for a catcher that cannot take them yet, and an app that does not run yet hears
nothing, so a slow editor never slows the rest (projects/be3/decisions/keys_are_never_held.md).
`beui_core::interact::forward::Replay` turns a `ForwardedInput` back into the
raw `Input` a platform would push (positions relative to the catcher over its
zoom, `PointersCancelled` for a press that ended unreleased, `PointerRested` for a
pointer the host reports as not having moved, which hovers what is under it but
points at nothing until it moves); the app host
fills its `InputBatch` with it, so an app's runner sees what a window's does.
An app has a `Replay` per view but its runner keeps one set of modifiers, so
the app's replays share one `Heard`: modifiers go out with a press or key only
when they differ from what the app last heard through any view. Modifiers are state,
like focus: a view that gets the keyboard (a click or key focuses it, or the host
announces it holding the keyboard) is sent `Input::Focus(true)`
and then `Input::Modifiers` of the ones held now, whatever the app heard before (`Replay`
forgets what it heard whenever the keyboard changes views, `Replay::modifiers_now`). A view
never hears the presses that made them held: Ctrl held, then a click on an unfocused view,
gives that view `Focus(true)`, `Modifiers(ctrl)`, then the click. Input made before a
screen is announced is dropped, and forgets what the app heard, so what
it held is sent with the next input that gets through.
An app's document, and each of a root's own surfaces (`BeuiSurface`), starts without the
keyboard (`use_document_keyboard()` false; a field draws neither its ring nor its caret) and
has it while any of its views does; a focused view that closes takes it away.
Whether its focus shows the ring is what it last heard itself, a key or a press, until it is given
the keyboard: the router that gives it says which moved it there (`Input::FocusVisible`), so a page
opened by a press shows none, and one gone to with Ctrl+Tab does.
A view can be given the keyboard before the app has matched it a window (a joined dock tab's
view, built again each time its group is shown, is given it at once): its `Focus(true)` has no
window to report to the document, so the runner tells the window `Focused` once it matches one
to a view that still has the keyboard (`ModuleRunner::tell_focus`, which wakes the app so it
asks the host for the frame that takes it in), and the document then gives the window its kept
focus or its first focusable, as for any window that takes the keyboard (but nothing in
one that starts with a bar whose presses leave the focus alone, whatever follows the bar: Tab
starts at the bar, and an editor whose content should take the typing focuses it itself).
A window's `Focused` keeps its place among the input that came with it (`Event::WindowFocused`):
what was typed or pressed before it still goes where the focus was.
Each window of a document keeps its own focus, as OS windows do: the keyboard given to one
window (a picker an editor placed, run by the same app) leaves another's focus kept, not
wiped, and that window gets it back when the keyboard returns. `kept_focus_within(node)` reads
what `node`'s window holds meanwhile, the document's focus only while the keyboard is there; a
dock asks it of the tab it leaves, so a tab shown while a dialog of the same app has the
keyboard still takes it over from the tab that had it. Likewise `use_window_keyboard(node)`
(`Document::window_has_keyboard`) says whether `node`'s window has the keyboard: where the
host places windows, only once it names that window (`WindowReport::Focused`), so another
window of the document taking the keyboard does not read as the dock's own.
`Editor::has_keyboard` says whether one of that editor's own views has it
(be-sdk-beui-platform's runner tells `Views::keyboard`), so of two chats shown
at once only the one typed in counts as focused. A restarted app's runner
starts over without the keyboard, and the host sends `Focus(true)` to the
screen that had it when it announces the screen again.
Input for a screen the host has not announced to the app yet is dropped,
as for an app that is not running; only whether it has the
keyboard reaches it, at that announce.
`BeuiTest` gives the editor's view the keyboard as it opens, and `blur` and
`focus` move it.

An event goes through, in order:

1. The runner. `beui-platform-drm` drops the input that wakes a blanked screen
   (`wake.rs`; projects/be3/guides/desktop/login_session.md, Screens turning
   off), on libinput's clock before the keymap sees it. A key is one `Event::Key` with its text and evdev code;
   `Event::Text` is text with no key.
2. `InputState::begin_frame` turns events into `PointerEvent`s, each where the
   pointer was then. A mouse event landing on a finger is the platform's copy
   of the touch and is dropped.
3. `interact`: per pointer event, one hit test, closing layers it is
   outside of, claims and capture, the pointer's session, and focus.
4. Keys, one at a time along the focus path (above). A key one listener takes
   is gone, text and all; a key bound for a program goes no further.
5. `forward::route`: the pointer to the catcher the router names for it (the
   one under it, or the one its press holds), keys, text and IME to the focused
   one.

So no editor reads the frame's events itself. A host showing several documents
in one frame (the inspector beside the program) gives each its share with
`Context::with_input`: `InputState::only`, `without_pointer`, and `Focus(false)`
/ `Focus(true)` around the time its keys go elsewhere.

## Focus

Tab walks visible controls in tree order and wraps within the view that has
the keyboard: an editor's page with its tool bars, each in a window of its own
(`Window`'s `group`), or a floating window (F6 moves on to another view). With
nothing focused, scoped shortcuts are heard in that view alone. A
document that is one of several its window shows (a root's own surface beside its
apps') calls `DocumentInput::set_tab_hands_on`: Tab past the last stop of its base
layer, or Shift+Tab past the first, leaves it with no focus and says so in the
window's requests (`tabbed_past`) instead, for its host to move the keyboard on
and `Document::tab_into` the next document at the end Tab came in by; a layer
that traps the focus still wraps. A
hidden or removed node loses the focus and hears `on_focus_change(false)`.
`tab_stop=false` keeps a control focusable by pointer and code but off Tab
(single-stop groups use it). `press_focus=false` on any `Interactive` or
control built on one makes a press anywhere inside it leave the focus, and a
text field's caret, where they are, unless the press is on something typed into
inside it, which takes the focus as ever. An app's view reports those places
(`FrameReport::keeps_focus`), so that a press on a bar in a view of its own also
leaves the keyboard, and a phone's keyboard, with the app's view that has it.
Every styled `Toolbar`,
and so a dock's `DockBarSurface`, is made so; a test reaches a bar's button with
the keyboard, not a press. `Document::input().watch_focused()` signals
the focus and `holds_focus(node_ref)` is a memo of whether it is inside a node;
`focus_held()` is one of whether any node has it.

`Input::Focus(false)` from a host means the window lost the keyboard only: the
runner lets go of modifiers and beui of held keys, but a press continues. The
runner says so to whoever takes its input, a program that takes it raw
(`Program::input`) too, with an `Input::Modifiers` of none before it, and as the
program goes to the background it lets go of the modifiers and cancels every
press in all its windows. A press whose release will not come ends with
`Input::PointersCancelled`
(projects/be3/guides/beui/platforms.md, Input).

## Text and the input method

Text arrives as `Input::Text`, pastes as `Input::Paste` (which travels the
focus path to the nearest paste listener that takes its format, as a key travels
to its listeners: projects/be3/guides/beui/platforms.md, Clipboard and paste), and input-method edits
as `Input::Ime`: a few operations every platform maps onto (compose, commit,
finish, mark, replace range, delete around, set selection), with ranges in
UTF-8 bytes. A focusable's `on_ime` gets them; without one, commits arrive
through `on_text`. A text area passes them to beui-text-editor-core as
`EditorCommand::Ime`, leaves keys to the input method while composing, and
reports `ime_cursor` and `ime_text` so the candidate window sits by the caret
(`ImeMirror` in `beui-web-input` keeps the web's hidden textarea in step). A
password field says so with `masked` (`ImeArea::masked` in the window's requests), and Android's
keyboard then suggests nothing and learns nothing of it. Copy and cut return a clip in `FrameOutput::copied` for the host to write to
its clipboard: a text area's is a `TextFragment` and its plain text. `clipboard_keys` on an `Interactive` (a terminal) tells
the web platform not to let the browser run its own copy, cut and select-all
(projects/be3/guides/beui/platforms.md, Clipboard and paste).

`ImeArea::keyboard` says whether to show an on-screen keyboard.
`Keyboard::Held` is a focusable with `keyboard=SoftKeyboard::OnPress` (a field's
`keyboard_on_focus=false`) that took the focus after a finger or pen press
elsewhere, or before any press or key: hardware keys work at once, but the
on-screen keyboard waits for a tap or a non-media key. A field that takes the focus as its view opens, over what the
person came for, is one: a search over a list, the files' search, an opened
document's text. One the person asked to type in (a rename, a dialog's first
field) is not, nor is a text taking the focus back from what the person inserted
in it from its tool bar (`TextAreaState::type_on`). Otherwise it is
`Keyboard::Shown { asks }`, where `asks` counts the presses that focused a field
or landed on the focused one, so either reopens a keyboard the person closed;
focus the program moves by itself does not. Nor does a page or window that gets the
system's focus back with the count it had. be3:root counts anew what its surfaces ask
(`numbered`), as two documents' counts say nothing of each other. The web's hidden textarea keeps the
page's focus throughout, for a real keyboard and the clipboard, with
`inputmode="none"` unless the keyboard is `Shown`: a browser brings one up for
any text focused after the page's first press. Whether it is up is judged by how much of
the page shows (`beui_web_input::room::Room`). An app's view passes its editor's answer
on as `Interactive`'s `keyboard`, replacing the document's own. beui's own
on-screen keyboard is in projects/be3/guides/beui/space.md, The on-screen keyboard.

A root guest's beui documents (be-sdk-beui-root's `BeuiSurface`) have the
host's clipboard and input method through `be3:root`: copies and pastes go to
`host.copy` and `host.paste`, the platform's input-method events reach the
document as input the root's router hands its focused layer, and the root
names the focused field's area (`BeuiSurface::ime`) as `frame-done`'s `ime`,
where the host shows the input method and its keyboard
(projects/be3/guides/apps/runtime.md, The root guest).
An app's paste is read for the app's view that has the keyboard, in the
formats that view's window takes (`window-requests.pastes`): its own ask
(`shell-message.paste`), or the paste shortcut routed to it unless its window
takes the clipboard's keys itself (`clipboard-keys`). The root
reads it through `host.paste` (`Embedded::paste_shortcut`), and what the read brings reaches that view only if it still has the keyboard
when it lands (`paste_into`), and an editor without the keyboard has nothing
read. A browser's permission prompt takes the page's focus, so the web platform answers a read
only once the page has it again, and with nothing after a press since (`AskedPaste`). A host that delivers the shortcut itself, as a page's browser does
(`host.paste-shortcut`), reads its paste event in the formats
`frame-done.pastes` names for the focused surface, and the root's router
sends what it brings to the focus when it arrives, except the one after Ctrl+V
to a window that takes the clipboard's keys, which hears the chord alone
(be-sdk-root's `page_paste_kept`; after Ctrl+Shift+V the paste reaches it, as a
page without a root lets it).
The root intercepts F6 and Shift+F6 as the router's chords and moves the keyboard
between the apps' screens as beui's `forward::cycle_focus` does
(`Embedding::cycle_focus`: in the order the layers are drawn, skipping popups and
layers no pointer lands on, with the root's dock one of them); a `Delivery` carries the modifiers held as it was
routed, since a batch of input ends with the modifiers already released.

## Touch

`Input::Touch` carries a device and finger id, phase, position and optional
pressure; the first contact drives the primary pointer, so pressables, sliders,
selection, focus and overlays work unchanged. A second contact or a cancel
cancels a pending tap. A second finger landing while the first is still held is
a secondary drag (`unstyled::gestures::secondary_drag`, as a right-button drag)
until the held finger moves, which makes it a pinch.

The core decides who owns a finger; unstyled recognises what it does
(projects/be3/decisions/beui_touch_claims_are_core_arbitration.md,
projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md). A finger may drift
`TOUCH_DRAG_THRESHOLD` and still tap (`unstyled::Press`). Past it, both cores
settle it with `settle_finger` on the axis it moved along most: the innermost
`Interactive` whose `takes` (a `FingerClaim`) holds that axis where it landed
owns it, so a horizontal swipe row inside a vertical scroll takes sideways
fingers and leaves the rest to the scroll, and every other owner of the press
hears `Press::on_cancel`. An owner drags it with `unstyled::Drag`. A finger held
still for `LONG_PRESS_DELAY` is settled once among the owners of its press: the
innermost whose claim holds (`after_hold()`, `.held()`) keeps it
(`Drag::on_held`, a reorder handle's lift); with none, it is a secondary press
for the innermost node under it that takes it (`Press::on_secondary_press`, a
context menu); with neither, nothing happens and lifting it clicks. A press's
`clicks` counts only those its owner heard, so two rows tapped quickly are clicked
once each; one node that draws many things tells them apart itself, as the canvas does
(`CanvasState::clicks_at`). On the web a claim
is also the node's `touch-action`, and a kept hold stops the browser panning.
Touch never hovers, and focus moves only once a gesture resolves as a tap. The
inspector's "Emulate touch with mouse" (Ctrl+Shift+I) turns the mouse into a
finger; tests use `be_sdk_test::BeuiTest`'s `tap`, `fingers` and
`secondary_drag`, as beui's `testing::Harness` does, and the shared drive
scripts in beui-tests (`drags`, `press`, `swipe_row`, `held_reorder`) run on
both cores.
