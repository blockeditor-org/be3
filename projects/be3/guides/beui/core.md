# Beui core

How a beui view is written and how the cores run it: views, the frame, layout
and measurement, base components, the HTML core and `beui-html`, and testing.

## Writing views

**Slots and child types.** A children slot names the child it takes:
`Children<ListItem>` (`List`, `Stack`), `Children<NodeId>` (`Scroll`),
`Children<CanvasItem>`, or `Child` / `Option<Child>` for one node. The child
types are all `Placed<P>`: a node plus the data its parent `P` keeps beside it
(a `Sizing`, a span), so a child built for one parent does not fit another and
the wrong kind is a compile error. A plain node converts into whatever a slot
asks for. A new parent implements `ParentKind` (and `BareChild` if a bare
`NodeId` should fit). A slot holds runs, not a flat list, which is how a
fragment, `Show` or `ForEach` fills places among siblings it does not own. A
`Vec` of nodes does not fill a slot; write a `ForEach` over the keys inside the
same `view!`. A slot may also be a render prop (`Render`, `RenderFn`, `Build`,
`BuildFn`, or an `Option` of one). `view!` hands the children to the slot's one
setter wrapped by how they are written (tags, `|| {..}`, `|value| {..}`,
`|value| <Tag />`), and the slot type says which it takes (`TakesBlock`,
`TakesUnitClosure`, `TakesClosure`, `TakesWith`): a child type takes tags that
build one, `Children` takes a run, and only a render handed a value takes
`|value|`. A new child type gets its impls from `child_type!`.

**Control flow.** Every control-flow component reads its value from `value`,
takes its children as its body, and takes a `fallback` for when there is
nothing to show:

- `Show` shows its body while `value` is `true` or `Some`. Over an `Option` the
  body is handed a `ReadSignal` of what is in it: `<Show value={picked}>|item:
  ReadSignal<Item>| ..</Show>`. That signal is set each time the value is read
  again, equal or not, so pass a memo when what is in it changes less often than
  what it is read from.
- `Match` shows the first `Case` that holds for `value`: `<Case is={Shape::Circle}>`,
  `<Case when={|shape: &Shape| shape.round()}>`, or both. A case is built when it
  becomes the one that holds and kept while it stays so, however the value
  changes.
- `Dynamic` builds its body from `value`, again when it changes to one that
  differs (`PartialEq`). The new body is built before the old one is let go, so
  one that claims something there is one of (a dock tab a joined dock takes the
  place of) finds it taken: keep such a body with a keyed `ForEach`.
- `Keyed` builds once per `key={|value: &V| ..}` and hands its body a signal.
- `ForEach` builds a row per item of `value`, in order, and keeps a row while
  its item stays. Without a `key` an item is its own key; with
  `key={|item: &T| item.id}` a row stays while its item changes. A row may also
  take its place, `|item: T, index: ReadSignal<usize>|`, and builds any number
  of children, moved together when the rows reorder. The `fallback` shows while
  the list is empty.
- `Loading` shows its `fallback` until what its body made has arrived.

What a body is handed follows one rule: a body built again on every change gets
the value (`Dynamic`, a `ForEach` row without a `key`); a body kept while the
value changes gets a signal of it (`Show` over an `Option`, a `Case`, `Keyed`, a
`ForEach` row with a `key`). A `||` body ignores what it is handed. A value
whose type comes only from what is passed (`Show`'s, `Dynamic`'s, `Keyed`'s)
takes a signal, memo or closure, never a plain value: a condition fixed when
the view is built is plain Rust, `cond.then(|| view! {..})`, since a plain
`Option` of a child (or of `Children`) fills a run but is built once. With a
`fallback`, a `Dynamic` or `Keyed` `value` must already be an `Option`.

**Their forms.** `Show`, `Dynamic`, `Keyed` and `Loading` return a lazy form
whose type says whether they always build one child, read from what the branches
build: `OneOf<C>` (exactly one: a `Show` with a `fallback` whose branches each
build one, a `Dynamic` or `Keyed` building one), or a run, `DynamicSegment<C>`
(any other number: several, or none, as a `Show` without a `fallback` or a
`Dynamic` or `Keyed` given `fallback=()` may build; `ForEach` and `Match`
always). Among a parent's run every form fills
its place with no node of its own, so a hidden `Show` takes no room and no
spacing. In a slot that takes one node (`Child` or `Option<Child>`), `OneOf`
becomes a host node holding the child it swaps: natively a bare `Frame` that
sizes to its child, on HTML a `display: contents` element that passes its placed
styles on to its child. `@test_id` and `@node_ref` on `OneOf` name that host,
which it then becomes even among a run; focusing a host focuses the child it
holds. A run where one node goes, or where a node is named, is a compile error
saying what to add: what is there only sometimes is given `<Frame />` as its
`fallback`. An either/or is one `Show` with a `fallback`, never two
`Show`s on a condition and its negation, and a choice among several is a
`Match`, never a `Show` per case
([decision](../../decisions/control_flow_in_single_child_slots_is_held_by_a_host_node.md)).
A component whose whole view is control flow returns `DynamicSegment<ListItem>`
(for a run) or `NodeId` (a host), which `#[component]` turns it into
(`ComponentOutput`). That conversion hides the body's type from inference, so a
body ending in `x.into()` or `Default::default()` names its type
(`NodeId::from(x)`).

**Modifiers.** `@test_id` (a one-word `Prop<String>`, carried on the node's
accessibility node as AccessKit's `author_id`, so it reaches `drive` and tests
only where the tree shows the node) and `@node_ref`. `@test_id` also names a
value child that implements `TakesTestId` (`ChoiceItem`, `MenuItem`): its
parent binds the id on the row it builds for it. Any `@path=value` expands to
`path(built, value)` after the component is built, in source order, and may
change the output type. A modifier works on the node itself (`NamesNode`); how a parent places
a child is a tag around it that builds the child that parent takes:
`<ListItem grow=1.0>` (a list or stack child's length: `grow`, `length`, `min`,
`max`, `shrink`, `align`, `gap`) and `<GridCell span=2>`. So
`<ListItem grow=1.0><Text>..</Text></ListItem>` is a `ListItem`, and only a list
takes it. Most `grow=1.0` children are the one child that takes what its siblings
leave; `<Spacer />` is an empty one that grows, to push the children after it to
the end.

**Other trees.** `beui-tree` knows nothing of documents, so its components and
control flow build any tree (`beui-html`'s DOM, a chat message):
[Building a tree](#building-a-tree).

**Value components** return a value instead of a node (`unstyled::MenuItem`,
`ChoiceItem`); they get a scope as long as their builder's, so data items can
hold context, memos and cleanups. Declare the type with `value_child_type!`.
`ComponentRef::fill`, `component_accessibility` and `component_placed` panic in
them, as they do outside any component.

**Components in traits and impls.** Mark the trait or impl block
`#[component]` as well as each method; props go on the trait's declaration.
Use them as `<A::View editor />`. A component method takes no `self`.

**Props.** Every setter `#[component]` writes takes `impl IntoPropValue<P, M>`
for the prop's declared type `P`, and each prop type says in `beui-tree`
(`prop_value.rs`) what it takes; the macro reads no type names but `Option`'s
(below). Every type takes
itself. A `Prop<T>` prop also takes a `T`, a signal or memo of one, or a closure
returning one, which it reads as a getter: `value={move || !hex.get()}`.
Pass a derived value as a closure. Make a memo instead when its output changes
less often than its inputs (a boolean from a scroll offset or a long list), so
what reads it is not woken for nothing, or when it is costly and read in
several places. Pass a signal or memo as it is, not as `move || memo.get()`. A closure
returns the prop's own type: the conversions a prop type adds with
`into_prop_via!` (a `Space` for a `Padding`) apply to values, signals and memos,
not to closures. An `Option<X>` takes what an `X` takes, or an `Option<X>` passed
on as it is; a `String` takes a `&str`; a `Callback<T>` takes an `FnMut(T)`, a
`Signal<T>` (which it sets) or a `Binding<T>`, and a `Callback<()>` also a
closure without arguments (`on_click={move || ..}`), called with `.call(())`; a
render prop takes a closure taking its handle (`|_| ..` when it ignores it), and a
`Build<C>` or `BuildFn<C>` one taking nothing. A plain type takes only itself, so
a `From` conversion a caller wants into a prop type of its own crate is an
`IntoPropValue<ThatType, M>` impl for the value's type, with a marker of its own
as `M`; for an `Option<ThatType>` prop to take that value too, add an
`OptionalTakes<Value, M>` impl on `ThatType` (`reactive::macro_support`). `beui-tree`'s own prop types instead have one `IntoPropValue` impl each,
keyed on the type and asking the type what it takes (`Takes`, implemented on the
prop's type), so a value a prop does not take is reported against the prop
rather than with a list of every type `IntoPropValue` knows. Every builder
method and function that takes a prop takes `impl IntoPropValue<Prop<T>, M>`
(or `<Callback<T>, M>`), never `impl IntoProp<T>`, so it takes what a tag would.

A setter is generic over what it is passed, so it is no coercion site, and three
things that coerce into a plain parameter need writing out:
- a function item for a `fn(..)` prop: cast it, `name={ThemeKind::name as fn(_) -> _}`;
- a closure for a `Box<dyn Fn(..)>` or `Rc<dyn Fn(..)>` prop: build the box,
  `{Box::new(f) as Box<dyn Fn(u32)>}`;
- an un-annotated parameter of a callback or named render closure whose body
  calls a method on it: annotate it, `on_change={|v: u32| v.max(1)}`.
A closure written between tags is typed by its slot, so
`<Show value={picked}>|item| { item.get(); .. }</Show>` needs none.

A prop whose last type argument is one of the component's own type parameters,
named by no other prop (`Show`'s `value: Prop<V>`, its `then: RenderFn<V::Handed,
B>`), takes what is passed without converting it (`Exact`), so that parameter
follows what is passed: a `Prop`, signal, memo or closure for the `Prop`, the
very value a closure builds for a render, a value as `Some` for an `Option<T>`,
a signal for a `Binding<T>`, and for a `Callback`, `Func` or `Children` what
they always take. The rule looks through `Option`, so an `Option<RenderFn<H, C>>`
takes what an exact `RenderFn<H, C>` does, as `Some`. A prop typed by a bare
type parameter takes its value as it is, and cannot be the children slot. Write
every type argument of a render (`Render<H, C>`,
`RenderFn<H, C>`); one handed nothing is a `Build<C>` or `BuildFn<C>`, and the
macro rejects `Render<(), C>`.

A tag's children are built in a `move` closure, so inside a render closure that runs
more than once, clone a non-`Copy` prop in a block head:
`<Show value={shown}>|| { let v = v.clone(); view! { <Text>{v}</Text> } }</Show>`.

**Ownership.** A node belongs to the scope it was built in and leaves the tree
when that scope is disposed, so a subtree that outlives its builder (one shown
through a `Portal`) is built in a scope that lives as long as it should.

**Updating from outside events.** A signal may be written from anywhere on the
UI thread (before or after `show`, a host callback, a polled future). The
document's effects wait for its next frame and the write wakes the window
([reactive.md, Zones](../reactive.md#zones)). `with_reactive_scope(document, f)`
is only for work that needs the document itself: `with_document`, creating
nodes or effects in its scope.

### Keeping a subtree

Three ways to take a subtree out of view. A `Frame` given `collapsed` stays built and
running in place, but is laid out at no size, draws nothing and takes no spacing in a
`List` (the HTML core gives it `display: none`): for something hidden for a moment that
must keep running where it is, as a `Reorder` row carried off its list keeps its carry. A
`Show` removes it. A `Kept` keeps it elsewhere, paused, to show again or move.

A `Show`, `Match` or `Dynamic` disposes the branch it hides. To keep one, with
its state, build it in a `Kept` under a `KeepAlive`:
`<KeepAlive><Show value={open}><Kept>{panel}</Kept></Show></KeepAlive>`. A
`Kept` builds its children the first time, shows them through a portal, and
pauses them (no effect runs) once it goes; the next `Kept` with that `key`
anywhere under the same `KeepAlive` resumes them and shows the same node, so a
subtree can move between parents. Without `key`, a `Kept` is the one unkeyed
subtree of its `KeepAlive`. `keep` (a `Vec`, or a memo of one) lists the keys
to hold: a key it drops is disposed once nothing shows it, and everything is
disposed when the `KeepAlive` goes. Keys of any `Hash + Eq` type share one
`KeepAlive`. Two `Kept`s with one key shown at once show it where the one
built last is. A `Kept` inside another one's subtree pauses and resumes with
it. A key in `awake` keeps running while hidden and reads as shown, for a
subtree whose purpose is shown elsewhere (a dock tab whose own dock joined);
it is still dropped once `keep` no longer lists it. A place outside a
`KeepAlive`'s subtree shows what it keeps with a `Kept` given `within`
(`keep_alive()`, read inside it).

`KeepAlive` and everything a `Kept` does with its scope are beui-tree's
(`beui_tree::keep`), written once for every tree. A tree's `Kept` is
`keep::kept` given the one thing the tree must supply: a child of its own that
shows a child it does not own while a prop holds it (beui's is a `Portal`).
A takeover then moves the kept child from one holder to another, never into two
slots at once, which neither the DOM nor the retained tree could represent.

A kept subtree belongs to the `KeepAlive`, which owns, pauses and disposes it,
but reads its context from where it is shown: while a `Kept` shows it, from
around that `Kept` (an overlay's presence, say), and while hidden, from around
the `KeepAlive` (`Scope::read_context_from`). What it reads as it builds comes
from the `Kept` that first built it; what it builds later, once moved, from the
`Kept` it moved to. Context that must follow a move between `Kept`s is read
lazily, with `use_context` inside the effect that needs it; a value captured at
build stays the first `Kept`'s. Inside, `kept_shown()` is a
memo of whether the subtree (and every one kept around it) is shown, for what
it holds outside itself and must let go while hidden. Each `Kept` adds a portal
node between its slot and what it keeps.

## Building a tree

Any tree gets `view!`, components, props and every control-flow tag from
beui-tree by saying what its child is and what keeps children. The mock DOM in
`projects/be3/crates/beui-tree/src/tests.rs` is the whole recipe in about 80 lines; the
tests beside it build three more (action rows as values serialised to JSON, an
id-based scene graph, markup rendered once to a string on a server), each
through `Show`, `ForEach`, `Keyed` and `KeepAlive`.

1. **The child.** A type the parent keeps (`DomNode`, an `Rc` element; a plain
   value; an entity id) implements `ChildValue` (empty unless a component
   attaches state to it) and `SlotChild`: `Stored`, how a parent keeps it, and
   `Node`, what a `ForEachRef` hands out. `child_type!(DomNode)` adds the impls
   that let it fill a slot, a run or an optional slot; a value with no identity
   uses `value_child_type!`, which stores it in an `Rc`.
2. **What keeps children.** The parent holds a `ChildList` of stored children
   and gives a `SlotHost`: `append` a fixed child, `open` a slot for a run
   (what `Show` or `ForEach` fills), and `fill` that slot with what the run
   holds now. `IntoSlotHost` turns the parent (or a handle on it, holding it
   weakly) into one.
3. **Components.** An element is a `#[component]` that makes the node, binds
   each prop with `create_binding`, and calls `children.mount(host)` on its
   `Children<C>` slot. A slot that takes one node is `Child` or
   `Option<Child>`; control flow there needs a host node, which the tree gives
   by implementing `IntoChild` for `OneOf<C>` (the mock's `host`).
4. **Kept.** A tree's `Kept` is `keep::kept` given a child of its own that
   shows a child it does not own while a prop holds it (the mock's `portal`
   element; a value tree's variant that reads the prop when it is written out)
   ([Keeping a subtree](#keeping-a-subtree)).

The macros name the first of `beui`, `beui-documents`, `beui-view`,
`beui-html` and `beui-tree` the calling crate depends on (`resolve_tree` in
beui-macros), so a crate depending on beui-tree alone writes `view!` with no
alias. A tree supplies its own modifiers.

## One layout per frame

A frame is input, then layout, then paint. Input is dispatched against the
rects the previous frame painted (what the reader saw when they clicked), one
event at a time in arrival order, and the effects each event woke run before
the next, so a key typed after a click reaches what the click focused.

Effects do not flush during an event's dispatch or the layout walk, except
inside `Document::build_within`, which lets a node build its own subtree while
it is laid out; `VirtualList` builds rows that way, so one walk fills its
window. Everything else layout decides (a scroll's position,
`component_placed`, `measure`, `on_laid_out`) is reported after the walk.
Whatever the reports change is laid out again, walking only changed nodes and
their ancestors, until nothing changes, so a frame never paints a layout the
tree no longer has. A frame lays out at most eight times; tests fail past that
(`fail_unsettled_layout`). Prefer driving paint over
layout from a report: a scrollbar's thumb paints at the position rather than
being laid out, keeping scrolling to one layout a frame.

A new window size lays out from the root, but every node offered the space it
had keeps its measurement, placement and paint.

## Insets

A `Frame`'s `padding` is offered to what it holds as insets. A child that doesn't take them is
placed inside them, as padding places it anywhere. A `Frame` with `takes_insets` reaches out over
them on the sides it names, to the edge they were cut from, and `on_insets` hears by how much, so
its content can keep clear (a scroll pads its content by it, a highlighted row its text):

```rust
<Frame padding=16.0 fill={theme.control}>
    <List>
        <Text>"In the padding"</Text>
        <Frame takes_insets={InsetSides::HORIZONTAL}>{picture}</Frame>
        <Frame takes_insets={InsetSides::HORIZONTAL} on_insets={taken} fill={theme.accent_soft} padding={taken}>
            <Text>"Lined up with the text above"</Text>
        </Frame>
    </List>
</Frame>
```

The styled `Frame` has `fill_insets` instead: a surface that reaches out over them on every side and
offers them on to what it holds, so its fill runs to the edge and its content stays clear. What draws
its own content (a canvas) reaches out whole, inside a `beui::canvas::Bleed`.

So a child never repeats its container's padding, as a negative margin would. `on_insets` is a
callback the caller fills with a signal of its own, since a `Frame`'s children are built before it.

What reaches a frame depends on where it sits:

- A `List` offers the insets across it to every child, the one at its start to the first shown and
  the one at its end to the last. A child that shows nothing in its place is neither (an overlay,
  a dialog, a list of nothing: `Element::shows`), but a `Frame` always shows, of no size too. A wrapping list offers none. Order along the list decides, not
  position: in a card taller than its list, the last child still reaches down by the card's bottom
  padding, short of its edge.
- A `Grid` offers each side's to the cells at that side, `Layers` all of them to every child, an
  `Interactive` and a `Portal` all to theirs, and a `VirtualList` the ones across it to its rows.
- A `Frame` adds its padding to what it was offered and has not taken, so a picture in a padded
  section reaches the card's edge. One given a fill, a radius, an outline or faded edges is a
  surface: it offers its own padding and nothing from outside it, and with `fill_insets`, of its
  padding what it took: the rest is clear of all it holds. What it is given decides, not how
  it looks: a row filled only under the pointer is a surface always, so nothing in it moves.
  One given a width or a height of its own, a fraction of its place included, passes on nothing
  from outside it along that, so a scroll in a box of 200 is 200 long. To bound a scroll that
  should still reach the edge of the surface it is in, give its `ListItem` a `length` or a `max`:
  the scroll reaches past those.
- Everything else (an `Offset`, so any scroll, a `Canvas`, an overlay) offers none.

A document's root is offered what its window keeps clear beside it (`Windows::set_safe_area`: the
system's bars, a cutout, a soft keyboard). The document is laid out clear of all that, and what
takes insets at the window's edge reaches under it: a page's scroll, whose content rests clear of
the bars and scrolls beneath them, and a backdrop. Its popups and dialogs stay clear, while a
dialog's scrim covers the whole window. The HTML core's root offers none, as the browser keeps the
page clear itself. An app's view is offered what its placer draws over it (`screen-request.insets`,
a phone's bar) the same way. An overlay held to an edge offers what it holds the same insets, those
of its window or, where it leaves an app's view, of the host's screen (`anchor-space.insets`): a
sheet's surface runs on under a phone's gesture bar or keyboard, its foot keeps what it holds clear,
and its stops are shares of what is clear.

A scroll that took insets tells its `Offset` (`insets`), and its `ScrollPosition` says how much of
its viewport they cover (`covered`). What is left is what counts as shown (`clear()`): what a
reveal, a sticky child, a page of the keyboard or of the scrollbar's track, a drag's edge band and
the scrollbar itself keep to.

A frame that takes insets measures as what is left of it without them, so its parent lays out as
if it reached nowhere; its own `width`, a fraction of its parent and its `measure` are of all of
it. A frame narrower than its parent still reaches out by what it is offered, on both sides.

Both cores work out what is taken with `beui_types::insets`, over their own trees, before laying
out: only when a document has a frame that takes insets, going over the children of what holds
one once each. A container of a new kind says what its children are offered in
`Element::pass_insets`, and in a `Role` on the HTML core (`beui-core-html/src/insets.rs`).

## Measurement

`measure(node)`, `measure_text(node)` and `lay_out_text` are in
`beui-view/src/measure.rs`. `measure` answers a node's own size and its place in
the nearest thing that moves what it holds (a scroll, a canvas, a `Frame` given a
`translate`, so a `Glide`), or in the window where none does. Moving what holds
a node therefore tells it nothing, on either core. Where it is in the window now is
`window_rect(node)`, which an event handler reads as it needs it and which tracks nothing.
`follow_window_rect(node)` is the same read in a memo or an effect, which it wakes at each
move: only what is placed by where a node shows reads it, a few nodes at a time (a popup's
anchor, a caret, the body of a canvas or a dock), never each row of a list. `report_size(node, size)`
keeps a signal at a node's size.
Two rects are compared only when both came from the same one of these. `measure_text` changes only with the
text's layout; the places it answers are looked up as they are asked for.

Natively layout says which nodes it placed anew and which spaces moved, and only
those with something measured in them are looked at (`beui-core/src/document/measure.rs`;
`FrameWork::told_nodes` counts them): a frame costs nothing for what is measured
elsewhere. The browser says neither, so the HTML core compares what is measured
each frame, looking at each element that moves or scales what it holds once
(`beui-core-html/src/measure/web.rs`).

The first call for a node answers where it is now,
on every core, so a handler that reads it at event time (a lift) needs no
`measure` call at build. Changes after may arrive a frame late: the HTML core
publishes them after the browser lays out. Native answers in the same frame, which virtual scrolling and scroll anchoring
rely on. `delay_measurement(true)` (`BEUI_DELAY_MEASUREMENT=1` for a driven
program) makes native late too; tests named `..._when_measurement_comes_late`
run key components both ways. On HTML that first answer reads the DOM, which
makes the browser lay out at once: don't call `measure` for each node in a loop
that builds or changes the tree, where each call lays out again; ask where it is
read (an event, an effect), or for one root.

A component that builds from its own size measures its root after building it
and writes a signal its content reads. Keep the last answer when it turns
`None` (a hidden panel then does not rebuild at zero; a memo given its
previous value does this), and build content
placed by the size only once the first answer is in. It may query the space it
was given, but if it also decides that space on the same axis it never
settles: give it its room from the parent on that axis. Children whose rects
are a pure function of the parent's size are placed in the layout pass itself
with `CanvasArrangement`, without lagging a layout (the dock's tiled panes).

## Coordinates

`pos`, `measure` rects and text geometry are in window coordinates, through
every space's scale and translation. Pointer callbacks also carry `local` and
`size` in the node's own layout units, so a node in a zoomed
`CanvasItem scales=true` hears a press the same as unzoomed
([pan_and_zoom.md](../pan_and_zoom.md)). A length of the node's own compared
with window positions is multiplied by the space's scale first.

A `Canvas`'s view is in the canvas's own points on both cores: its origin is
where the world's origin sits from the canvas's corner, so a canvas a parent
moves or a scroll carries takes its items with it. A window position is in a
canvas's points once the canvas's corner (its `measure` rect's `min`) is taken off.

## Platforms, the runner and input

A platform only translates native input into `Incoming`; everything a frame
does is `Runner::frame`, and the runner's intake is the one place `Input`
becomes `Event`s (drive, the on-screen keyboard and tests push there too).
Input pushed without `Incoming::Time` happens at the frame clock's `now`, so
tests step time by stepping frames. [platforms.md](platforms.md) has the
runner, coalescing and each platform's input traps.

A frame may come long after its input, so what is timed goes by when each event
happened, not by the frame's `now`: a finger is held only if it rested long
enough before the event that ends it, and a timer due after the frame's first
event fires once all of them are handled, so a release or a leaving pointer stops
it. Such a frame hears only where a pointer last moved, so a move past the
drag threshold is a drag however late it is, and no timer fires before a first
event that is a move. A handler asks `input_time()` for
how long something was held, rested or away; `now()` is for what is drawn.

## Develop a base component

A primitive is declared once in `projects/be3/crates/beui-view/src/components/<name>.rs`:
its `#[component]` and a `<Name>Props` struct with a field per prop, which the
component fills and hands to `Active::<name>(props)` (see
[the contract](#the-contract-both-cores-keep)). Each core has a body in
`src/native/<name>.rs` (over `beui-core`'s `Document`) and `src/html/<name>.rs`
(over `beui-core-html`) taking the props, and its `Backend` impl in `native.rs`
or `html.rs` calls it. A node whose two bodies would be the same (`GridCell`, the
data a grid keeps beside a child) is built in the component, with no method on
`Backend`. Hooks follow the per-core module pattern from `src/reactive.rs`.

Natively the node lives in `projects/be3/crates/beui-core/src/base/<name>.rs` (registered in
`base.rs`): a struct holding its state and child ids, an `Element`
implementation, and `Document::create_*`/`set_*` methods. The `beui-view` body
creates it with `with_document` and binds each reactive prop to a setter with
`create_effect`. `create_*` returns a `NodeOf<XNode>`, so setters cannot be
handed another kind of node; code holding a plain `NodeId` asks
`arena.kind_of::<XNode>(id)`. Base nodes are normally the only layer that
mutates a `Document` directly. The `base` module is private: re-export what is
meant for composition from `beui::reactive`, and keep helpers for one unstyled
control crate-private.

`Document` keeps a struct per concern, each a private field of it:

- `DocumentRequests` (`requests.rs`, `Document::requests`): what it asks of the platform (the clipboard, the
  share sheet, a paste, file dialogs).
- `NodeTestIds` (`test_ids.rs`): the test ids its nodes carry.
- `FrameTimers` (`timer.rs`): its timers, those armed and the frame each fires
  in.
- `DocumentActions` (`actions.rs`, `Document::actions`): the hooks that run requested actions, the
  groups it publishes, and which window hosts which.
- `DocumentPreferences` (`preferences.rs`, `Document::preferences`): theme, motion, canvas touch,
  text scale, main pointer and colour definitions.
- `DocumentInput` (`document_input.rs`, `Document::input`): where the focus is and is going,
  what the keyboard and the input method hold, and where the pointer last was.
- `DocumentWindows` (`window/hosted.rs`, `Document::windows`): its windows as
  its host opens, places and shows them.
- `NodeComponents` (`component_records.rs`): the records of the components
  that built each node, and the state they leave on it (`api`).
- `Measurements` (`measurements.rs`): what layout measured of each node
  (sizes by offer, baselines, min widths, least lengths), kept to answer the
  same ask again; `Document` decides when an answer is current.
- `Placements` (`placements.rs`): what each node was placed with, the
  children it placed, and the nodes placed so far in a pass.
- `Culling` (`culling.rs`): the lines of the open overlays, of what is to be
  revealed and of the focused node (down to a scroll within it), walked once a
  layout pass, which layout never culls.

A concern is reached one way: through the accessor named above
(`document.requests().copy(clip)`, `document.preferences().motion()`), never
also through a method of `Document` that forwards to it; the context's are
reached through `Document::context()`. `Document`'s own public methods are the
tree, layout and paint, and what walks or marks the tree or makes its layout
stale (`find_test_id`, `window_of`, `focus_ancestry`), which one concern's
struct cannot do alone. Put new state of a concern in its struct and new
methods on it, public only where something outside beui-core calls them.
`Context` follows the same rule through its handles (`ctx.clock()`,
`ctx.windows()`).

Views read a document's input on `Document::input()` (focus, keyboard, touch,
finger taps, modifiers, intercepted keys) and what its host does with its
windows on `Document::windows()` (whether it opens or places them, fullscreen,
work areas), listen for keys on `Document::keys()`, follow its preferences as
they change on `Document::preferences()`, and read its frames' measurements on
`Document::performance()`; a platform answers the program's clipboard, share
sheet and file dialogs on `Context::requests()`.

What is `Document`'s own is split by file into child modules of `document`,
each an `impl Document`: `document/frame.rs` (a frame's phases,
`show_content`), `document/layout_loop.rs` (laying out until settled),
`document/arena.rs` (removing subtrees) and `document/paint_check.rs` (the
core's half of checking paint).

`Context` is split the same way, each a crate-private field of its inner state:

- `SimulationState` (`simulation.rs`): what it simulates for development and tests
  (touch with the mouse, the inspector's input simulation, another screen's
  size and density).
- `RequestsState` (`platform_requests.rs`): what it does for its documents
  through the platform (the clipboard, the share sheet, pastes, file dialogs).
- `WindowsState` (`context_windows.rs`): its windows (the main one's state
  and requests, the others it knows and shows, layer spaces and escaped
  layers), and what it does with them.
- `DriveState` (`context_drive.rs`): what a driver asks of a running program
  (hits, components, overflows, whether input is automated, the frames and
  messages it holds back).
- `ActionsState` (`context_actions.rs`): the actions it publishes to its host
  each frame, each document's as it last published them, and those it is
  asked to run.
- `AccessibilityState` (`context_accessibility.rs`): its accessibility
  fragments and actions.
- `PaintRecorder` (`paint_recorder.rs`): what its documents paint in a frame
  (layers, groups, the frame of each node painting, reported damage and moves)
  and what the frame before was painted at; it settles the moves.
- `Scale` (`scale.rs`): the platform's pixels per point, the zoom, and what
  applies.
- `PacingState` (`pacing.rs`): whether its window is seen, the refresh interval,
  the next present and the last prepared frame: display pacing only.

A concern is reached one way: a handle `Context` lends, a thin value borrowing
it that holds all of the concern's methods, those that ask for a frame
included. They are `ctx.clock()`, `preferences()`, `windows()` (what the
program asks of its windows and what they report), `cursor()` (its icon and the
pointer's lock), `text_input()`, `requests()`, `accessibility()`,
`simulation()`, `pacing()`, `drive()`, `actions()` and `software_keyboard()`.
`Context` itself keeps running a frame, drawing in one (`painter`, `push`,
`layout`, `clipped`, `scaled`, damage), its input, its pixels per point, asking
for a frame (`request_repaint`), what it is told once (its fonts, renderer and
waker), and whether a touchscreen is attached, which a platform reports as its
devices come and go. What only beui-core calls is crate-private.

What a frame produces (`FrameOutput`, `WindowOutput`, `EscapedOutput`,
`Moved`) is `beui_core::frame_output`.

The `Element` methods and arena accessors document their contracts. What spans
them:

- **Linear layout.** Anything computed across children is linear
  (`layout::share`). Measurements are memoised per offer, so `measure` must be
  a pure function of the node and its constraint. Reach children through
  `beui_core::layout`, never another element's methods.
- **Setters** pick the arena accessor by what reads the field (`get_mut_as`,
  `paint_mut_as`, `state_mut_as`, `state_mut`), and call it only on a change.
- **Spaces.** Each node lays out and paints from its own origin, so a node that
  only moves keeps its layout and shapes, and a scroll or canvas content space
  (`Document::enter_space`) makes scrolling and panning change one translation.
- **Retained paint and damage.** A node records a tree (`display.rs`) of shapes,
  children by id and groups; the new tree is set against the old by identity to
  find damage, and a scrolled group becomes a copy (`WindowOutput::moved`)
  instead. A window copies at most one move a frame, by a whole number of
  pixels; with two or more, none is copied (`Context::settle_moves`). What its
  other documents and shapes paint under the moved area, by their shapes rather
  than their bounds (a document's root spans its window), takes the copy away,
  but for a fill or a hole (`Shape::Punch`, what glass shows through) that looks
  the same all over it (`paint::even`);
  what they paint over it, and what they damaged in it, is painted again where
  it is and where the copy carried it (the inspector beside a page, its repaint
  flashes). A move inside `Context::clipped` or `scaled` (screen simulation, a
  zoomed inspector) is always painted again instead. Every presenter copies a
  move and paints the rest: the standalone one and a DRM screen
  (`Screen::change`) on the texture holding the frame before
  (`Renderer::shift`), an app's surface (be-sdk's `Damage::Moved`) and a root's
  own from the texture shown to the one drawn next (`Renderer::draw_onto`),
  since those are drawn on two in turn; what that one lacks besides is painted
  with the frame's own damage. Told as changed are that damage and where a move
  landed. A move meeting other damage not yet painted is painted where it
  landed. `settle_moves` checks whole pixels at the window's scale only, so a presenter drawing at a scale of its own (a mirrored DRM screen)
  checks again at that scale and paints the move again when it is not whole.
  An app's view erased under its overlays paints a move meeting one again. A
  layer that escapes its window (an app's sheet, dialog or menu) has damage and a
  move of its own, settled in its host's coordinates (`Document::escaped_views`),
  and is painted whole only when it is placed anew. A
  frame's `opacity` records a `Group::Mask` that fades its
  subtree as one picture: beui-renderer-wgpu draws it as a Vello opacity layer,
  and a painting holds it as a `Content::Group` the rasterizer
  (beui-paint-raster, vello_cpu) composites the same way, so overlapping shapes
  inside do not show through each other. Only a group holding a `draw_gpu`
  drawing or a filter goes offscreen: its bounds within the damage are drawn
  onto a layer of its own (`group.rs`), which is painted at the opacity. A group
  holding one shape that cannot overlap itself takes the opacity into its colour
  when the display is recorded (`paint.rs`, `folded`) instead, and the renderer
  does the same with a group of a few shapes that lie apart (`apart`), as a
  disabled row's icon and text do. A punch inside a
  group also erases the target beneath it at the group's opacity. A Vello
  layer costs textures as large as itself and draws what it holds twice, so the
  renderer keeps to layers for what needs one. Those textures go with the first
  frame that shows nothing drawn on one (`Renderer::keep_layers`); Vello's renderer, which each surface has one
  of, stays. A square hole on whole pixels at
  full strength takes none: what lies before it in the scene is drawn around it
  (`scene::clipped`), and what earlier scenes, drawings and filters left there is
  cleared before its scene is (`Onto::erased`). A punch over nothing, as a glass
  sheet's in its own see-through surface, is left out, and a scrim alone beneath
  one is filled around it (`punches::settle`). Each run of shapes is drawn once in
  each rect of the damage, since Vello draws what is clipped to a rect as
  rects but makes strips of everything clipped to a path. A rounded, turned,
  half-covering or fractional hole, one in a group or a fade, over anything else is erased
  destination-out, on layers of the damage's size. Edge fades (`fade_edges`)
  over one opaque colour, as a page mostly is, take none either: the items are
  drawn as they are and the colour over them, as a gradient across each faded
  edge (`scene::run`, `scene::lays`), and a lone fill on a ramp is filled with the
  gradient itself. Over anything else only what lies on a
  ramp, and within the damage, goes on an isolated layer, with a
  destination-in gradient across each faded edge. A frame's `clip` records a
  `Group::Clip`, or with round corners or a turn a `Group::Round`: the renderer
  clips to its path only the runs it cuts something of (`Rounding::holds`), and a
  painting keeps it in each primitive's `rounds`. Each shape is cut by itself, so
  where several overlap on the curve draw an outline over it.
  A rect's edges and widths are rounded to whole pixels as it is drawn, and so is a stroked path
  of level and upright lines alone, a pixel wide or more (`beui_vello::stroked_path`); any other
  path is drawn where it is.
- **Checking paint.** Tests install beui-devtools' `PaintVerifier` on their
  thread (`beui_core::paint_tools::install_paint_tools`): every frame then
  paints again from scratch and fails when the retained painting differs or
  changed outside the damage. The core repaints and names the nodes; the
  verifier compares. Each frame's accessibility tree is made again from scratch
  too, and fails where the kept one differs, as marks alone keep it
  (projects/be3/guides/performance.md). `BEUI_OVER_REPAINT=1`, or
  `PaintVerifier::detect_over_repaint`, reports frames that damage over four
  times what changed.
- **Seeded input.** beui-demo's
  `seeded_input_keeps_the_demo_painting_settled_and_deterministic` drives the
  whole demo with pointer, key, text, touch, back, focus, clock and resize
  input drawn from a seed, under the paint verifier and the unsettled-layout check.
  It runs each seed twice and fails when a frame differs between the runs or
  the second leaves more reactive values alive. Its seeds and steps are
  compiled in: `./scripts/buck test -c beui.fuzz_seeds=60 -c
  beui.fuzz_steps=400 //projects/be3/crates/beui-demo:test -- --test-arg --nocapture
  seeded_input` runs it longer than verify's few seeds, and `-c
  beui.fuzz_seed=N` replays the one seed a failure names.

## Cores

### One public API

Code that type-checks on one core type-checks on the other; only bodies differ.
be-tool-fix-rust-source enforces the layout:

- Every public item of beui-view and beui is declared once in shared code
  (node-free values in beui-types, the rest in beui-view's shared modules);
  `src/native/` and `src/html/` give only `pub(crate)` bodies. A handle that differs by core (`TextGeometry`, `Painter`, `Timer`)
  is one type with a private per-core field; a method only one core can give is
  not on it.
- One-core items (`beui::native`, `beui::html`) live only in the modules
  `ONE_CORE_MODULES` lists in `projects/be3/crates/be-tool-fix-rust-source/src/core_api.rs`,
  each with its reason.

### The contract both cores keep

The base nodes are a typed contract, `Backend` in
`projects/be3/crates/beui-view/src/contract.rs`. It has a method per base node taking that
node's props struct and returning what the node's component returns (a `NodeId`
for most, a `TextItem`, `CanvasItem` or `Root` for those), plus the services
both cores give: `measure` and `window_rect`, what `TreeNode` asks of a node
(focus, overlays, reveal, offsets, text; `node_*`), and
`sort_in_document_order`, which unstyled parts that register with a root use to
order their items. Its supertrait `ActionsHost` is what unstyled's action
registry (`beui-components-unstyled/src/actions.rs`) asks of a document (the
focus path, which window hosts which, listening for keys, running requested
actions, publishing groups), reached through `beui_view::actions_host`.
`native::Native` and `html::Html` implement it, and
`contract::Active` names the one `--cfg beui_html` chose, so adding a prop, a
node or a service is a compile error on both cores until both give it.
`./scripts/verify` builds both on every run: the native one natively, the HTML
one as wasm (for `beui-tests:web-test`) and on the host (each `html-test`).
`Overlay` and `WindowLayer` share one, `OverlayProps`: their props, with the
scrim their content's `Backdrop` sets; `Interactive`'s is `InteractiveProps`,
its props as the component takes them. A core that does not do a prop yet still
binds it and drops it (`let _ = (..)`), naming it where it is ignored.

Outside the trait, deliberately:

- Handles that hold a per-core value in a private field: `TextGeometry`
  (`measure.rs`), `Painter` and `TextBlock` (`painter.rs`), `Timer`
  (`animation.rs`) and the data a `TextItem` keeps
  (`text::ItemData`, `text_children.rs`). Putting them on the trait needs an
  associated type each, for no check the shared field does not already give.
- Hooks and helpers that are one function per core with no props: `reactive.rs`,
  `drag.rs`, `window.rs`, `selection.rs`, `animation.rs`,
  `colors.rs`, `file_picker.rs`, `file_saver.rs` and `component_ref.rs`
  (`tree::set_component_state`), and the per-core helpers they reach in
  `nodes`/`reactive`: `tree_local` and the preference hooks (`use_preferences`,
  `use_preference_layers`, `use_preference_layer`).

Document order is each core's: natively the retained tree, on HTML the page's
elements. An overlay's elements sit in the page's top layer, so nodes in
*different* overlays may sort differently on the two cores; nodes within one
overlay (a menu's items) agree. The HTML core on the host (server rendering
and `html-test`) has no live page and leaves the order as given.

- Whatever layout decides may come a frame late ([Measurement](#measurement)).
- On HTML the browser owns focus: `set_focus` and `focused` bindings go through
  DOM focus, so focus has moved only once code hears so.
- A node built with `focused` leaves the focus to one within it that was built with
  it too (a row made with the field for its name); set true later, it takes it.
- Each core does the best its platform allows: the browser's selection, find in
  page and scrolling into view; native's frame-perfect layout.
- Every feature exists on both. Where HTML cannot do it yet, its body is a
  visible stand-in (an outlined pink box, or an ignored prop) listed in
  projects/be3/plans/deferred/html_core.md.
- Colours are `Color`s that may reference declared variables, so a
  server-rendered page and both cores agree; on HTML they become `var(--…)`
  and follow the scheme without a redraw.

The inspector and app hosting are native only; `beui::can_open_inspector()`
says in advance whether one opens. On HTML a `Window` shows as its
overlay and `window_of` is always the main window.

### The HTML core

Each primitive is one element styled with inline CSS (`Overlay` a `<dialog>`
placed by CSS anchor positioning, `Drawing` an inline `<svg>`,
[decision](../../decisions/beui_drawing_is_inline_svg_on_html.md)). `Offset`
scrolls the element itself, so the browser's own scrolls are adopted
([decision](../../decisions/beui_html_scroll_uses_the_element_scroll_position.md)).
The root is fixed to the viewport and holds the colour variables, so every
overlay's element stays inside it. Containers with behaviour
of their own (`scroll`, `rows`, `canvas`, `overlay`, `portal`, `text`) are
modules of `beui-core-html`, each registering a pass with `frame::on_layout`
that runs before paint; `ResizeObserver`s call `frame::relayout()` so a resize
is corrected in the same frame.

A `Frame` that takes insets has a second element, its slot (`document::create_reaching`): what its
parent sets to place it and its own lengths go on the slot, less what it takes, and its element
fills the slot and past it by negative margins.

An `Interactive` that drags captures the pointer on press, so the drag goes on outside it,
unless a node inside it takes that press's click (a button in a `Reorder` row, a dock tab):
a captured pointer's click goes to the capturing element, so it captures only once the press
moves a drag's threshold, following the press on the window until then
(`beui-core-html/src/interactive.rs`).

Back is the browser's back, reaching what `Dismiss::Back` reaches natively
(projects/be3/guides/beui/overlays.md, Back and `BackSlide`).

A component's accessibility node becomes ARIA through the one table in
`beui-core-html`'s `aria.rs`. Drive lines come from the accessibility nodes,
not the ARIA, so they read the same on both cores. A `Frame` given
`inert` leaves the tree and the Tab order with all it holds and takes no press,
which goes to what lies beneath (natively it is skipped and its subtree described
again when the flag changes; on HTML it is `inert`), for what nobody is to use yet:
a fixed list's empty slot while the row's preview floats, a page beneath the one shown.

**Running and server rendering.** `beui::html::run(element_id, build)` starts a
program; `render_to_string` on the host and `hydrate` in the browser serve a
page that shows before any script runs. The server knows nothing of the browser's
preferences, so a style that goes by the main pointer (text size, what is tall enough to
tap) is sent for a mouse and for a finger, under media queries; hydrating gives each
element the style its view has in this browser. projects/be3/crates/be-server-portal-ui is the worked
example (projects/be3/guides/running/web.md); a program whose `main` is
`beui_host_window::main!` runs on this core as it does natively, as beui-demo's
`:web-html` does (projects/be3/guides/beui/programs.md).

## HTML: strings and live DOM

`beui-html` builds ordinary HTML elements with `beui-tree` components and
control flow, independent of the GUI's layout and paint. It serializes to a
string anywhere (`render`, `render_fragment`, `Node::to_html`) and on wasm also
builds live DOM (`beui_html::dom`). Elements are components in
`beui-html/src/elements.rs` (import `beui_html::elements as html`); add missing
standard attributes there. Style with classes and one `<Stylesheet css=... />`.

### Live DOM and hydration

`dom::mount(container, || view! {..})` builds browser nodes; `dom::hydrate`
claims the nodes a server rendered from the same view. Keep the returned
`Mounted` for as long as the page is live. Changes then patch nodes in place:
a control-flow fill moves nodes only between its two anchor comments
(`<!--[-->` and `<!--]-->`), so rows a `ForEach` keeps keep their DOM nodes. A slot opened on an
element already in the page puts its anchors there at once, which re-places the
element's children: O(children), so open slots while building, not per frame.
Hydration walks tree and page in serialization order and trusts the server's
attributes but the style; a mismatch warns in debug builds and builds that node fresh, never
panics. A text field typed into before the page hydrated gets an `input` event
once its handlers are attached, so its signal holds what was typed. Handlers
are `Callback<beui_html::Event>`, whose methods compile on both backends; the
string backend ignores them. The live backend flushes after each handler;
signals set elsewhere need a flush the host installs with
`beui_reactive::wake_with`.

## Test and verify changes

Every test that runs a document runs it through
`beui_host::native::testing::Stepped`, the way a platform does: the real
`Runner` under a drive layer, on the headless `Simulation`, with a gpu-free
`Screen`, the clock stopped and one frame interval per frame.
`testing::Showing(document)` is a `Document` as a program.

- It is a `testing::Gui`, the one test surface it shares with an editor's
  `BeuiTest`: gestures (`click`, `drag`, `scroll`, `type_text`, `key`, ...),
  reading by test id (`shown`, `rect_of`, `label`, `reveal`) and `settle` are
  written once on the trait, and `testing::Snapshots` has `record` and
  `snapshot`. Gestures are `drive`'s commands, sent through the drive layer, and
  each paints its frames and settles as `drive` does before it returns; a
  failure prints the steps as `drive` commands, which replay against a `:dev`
  program. `drive(words)` sends any other command (`wait`, `pause`, `tree`).
- `frame(inputs)` pushes raw `Input`s in points through the runner's intake
  and paints one frame, so send what a platform would (`Input::Modifiers`
  before a chord); a `Context` takes no `Event` directly.
- `snapshot(name)` (the frames `record` kept, or the current one),
  `snapshot_layers(name)` and `snapshot_window(name, id)` compare paintings ([testing_a_gui.md](../testing_a_gui.md)); any other
  painting goes through `beui_paint_snapshot::assert_painting`.

beui's own tests use `Harness` (`projects/be3/crates/beui-host/src/tests.rs`), a `Stepped`
with settling off that is a `Gui` through `testing::Wraps`; a block editor uses
`be_sdk_test::BeuiTest`.

**Both cores.** Behaviour that must match goes in a shared screen and script in
projects/be3/crates/beui-tests, run natively, natively with late measurement, and in
Chromium (testing_a_gui.md, 7). Browser paintings come from `render_to_string`
on `linux_x86_64_html`: `./scripts/test //projects/be3/crates/beui-view:html-test` for
primitives, `//projects/be3/crates/beui:html-test` for components, and
`//projects/be3/crates/be-server-portal-ui:test` for the portal's pages; build the page's
style from `stylesheet("/")` so text uses the bundled fonts. A painting holds of its page's
styles only the rules and the colours that the page uses (`BrowserSnapshot::new`), so a
change to others leaves it as it was. They show layout,
colour and text, not what needs browser layout (marks, carets). These and the
Chromium tests are thorough tests, which `./scripts/verify` leaves out: run
`./scripts/verify --thorough` after a change to the HTML core
(projects/monorepo/guides/buck2.md, What verify builds).
