# Which presses a node takes is declared; unstyled `Press` recognises them

An `Interactive` says which presses it takes with one mechanism prop, `presses: Prop<Presses>`
(`primary`, `secondary`, `middle`; none by default, in `beui-types/src/input.rs`). Both cores
read only that prop for what used to follow from a press callback being set:

- **Touch reach**: a node that takes primary or secondary presses (or captures them over its
  whole area, `capture_presses`) is a touch target, which a finger landing within `TOUCH_REACH`
  of it reaches. `touch_target` stays the opt-out.
- **Owners and arming**: a node that takes primary presses, on the press's path up to the first
  that captures it, owns the press: the core arms it (`on_active_change(true)` before anything
  else hears the press) and hands it the press's raw stream.
- **Secondary routing**: a secondary press (and a finger held still, below) goes to the nodes
  under it that take secondary presses, innermost first until one answers that it took it.
- **Middle clicks**: the innermost node under a middle press that takes middle presses owns it,
  and the press reaches nothing outside it.

An owner hears its press through `on_pointer`, as a `PointerInput` whose `press` is set (the
press as its owner sees it: where, the click count, the window, the pen), apart from what the
node hears as a listener, whose `press` is none. Natively an owner hears the press go down, each
move, the release (with `inside` saying whether it ended over the node in the window it began
in) or a cancel when it loses the press. On the HTML core it hears the press go down, the
browser's `click` as the release (so a click the browser makes for a screen reader, with no
press before it, is one too, of one click), `pointercancel`, a mouse's `contextmenu` as a
secondary press, a finger held still past `LONG_PRESS_DELAY` (timed on the frame clock) as one,
and `auxclick` as a middle one.

Every press an owner hears go down ends, on both cores, with a release or a cancel. On the HTML
core a press released off the node, or over it with no click following before the next frame
(a finger past the browser's tap slop, an inner node's click that stopped there, a hold), ends
with a cancel.

Nested owners differ by core. Natively every owner on the path up to the first node that
captures the press hears it and clicks. On the HTML core a node that clicks stops the browser's
`click` there (`stop_propagation`, as a `<button>` inside a clickable row would want), so only
the innermost of nested `Press` nodes clicks and the others hear a cancel; capture a press
(`capture_presses`) where natively only the inner one should click. A node with
`leaves_controls` (a collection's entry) is no owner of a press on a control inside it, a
focusable node, on either core. The entry says so rather than each control: a control that
captured its presses would also keep them from what is between it and the entry, which may say
that a press there leaves the focus alone.

`unstyled::Press` recognises from that stream, once, for both cores: the press (`on_press`),
a tap or click (`on_click`, `on_click_at`: released inside, and for a finger not moved past
`TOUCH_DRAG_THRESHOLD`), a secondary press (`on_secondary_press`, from a mouse button or a held
finger) and a middle click (`on_middle_click`). It sets `presses` from the callbacks it was
handed, so a node takes exactly the presses something hears. `unstyled::Button` is built on it,
and so is every other press in beui and the apps: nothing hands `Interactive` a click.

Assistive-technology activation stays `on_activate` (natively through `activate_focusable`; on
the HTML core a real `<button>` where `unstyled::Button` picks one), not a press.

## Left for the drag step

These stayed in the core with the drags, until projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md
moved them (the hold is a claim both cores settle; `Drag`, `DragSource` and `Press`'s pressed
state recognise the rest; hover stays raw):

- The hold timer natively: a finger held still past the long-press delay cancels the press for
  its owners (so nothing drags or clicks after it) or lifts a node that lifts on a hold; the
  core then routes it as a secondary press, which `Press` hears like a mouse's. The HTML core
  times it for a node that takes secondary presses and keeps the browser's own `contextmenu`
  off it. Both become
  `Press`'s own frame-clock timer over an `AfterHold` claim once the drag recogniser can be told
  the hold took the finger.
- `on_long_press_drag`, `repeat_drag` and `on_drag`, and the carry of `drag`, which marks its
  node as taking primary presses (it always owned them, through the press callback it wrapped).
- `on_hover_change`, `on_pointed_change` and `on_active_change`: the carry and the keyboard's
  active state (`key_active`) read them.

## Why

A core gives mechanisms (projects/be3/decisions/beui_behaviour_lives_in_unstyled_components.md). Before,
both cores recognised clicks (natively in `pointer.rs`, on HTML from the browser's events) and
each derived reach, ownership and routing from which callbacks were set, so a new recogniser had
to be a new `Interactive` callback in two cores. Declaring the presses keeps what a core must
know before beui code runs (where a finger reaches, who owns a press) a prop, as
projects/be3/decisions/beui_hit_areas_are_declared.md does for areas, and leaves recognition to code
written once.

## Rejected

- `Press` as a node of its own around its content: an extra `Interactive` changes the press's
  path (its owners, its focus target, what captures) and adds an element on the HTML core.
  `Press` is a value whose `presses` and `on_pointer` go on the `Interactive` that has the
  focus, keys and the rest.
- A callback of its own for an owner's stream beside `on_pointer`: two raw pointer callbacks
  for one node to choose between. Marking the owner's samples (`PointerInput::press`) keeps one.
- Keeping `on_click` on `Interactive` as a convenience over `Press`: two ways to press.
