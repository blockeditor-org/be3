# Reactive core

`projects/be3/crates/beui-reactive` is a single-threaded reactive graph with no dependencies:
signals, memos, effects, and the scopes that own them. beui is built on it: the
`view!`/`#[component]` runtime in `projects/be3/crates/beui-tree` and the bindings to
`Document` nodes in `projects/be3/crates/beui-view/src/reactive.rs` are re-exported as
`beui::reactive`. The items carry doc comments with their invariants; this
guide is how they fit together. `./scripts/buck run
//projects/be3/crates/beui-reactive:example-retained` is a small complete program, and the
crate's tests are in `projects/be3/crates/beui-reactive/src/tests/`.

## Handles and ownership

Every handle - `Signal`, `ReadSignal`, `Memo`, `Reader`, `Source`, `AsyncMemo`, `Trigger`, `Effect`, `Selector`,
`Stored`, `StoredCell`, `KeyedStore`, a `#[derive(Store)]` store, and beui's
`Callback`, `Binding` and `NodeRef` - is a `Copy` key into a thread-local arena,
not a reference count (projects/be3/decisions/reactive_handles_are_copy_arena_keys.md), and
two handles are equal when they name the same value. So a `move`
closure takes its own copy for free, and a struct made only of handles derives
`Clone, Copy` and is passed by value. A closure that needs an owned value (a
`String`, a `Prop<String>`) clones it in a block around the closure:
`create_memo({ let label = label.clone(); move || named(label.get()) })`.
State several closures share that is not reactive goes in one `store(value)`
rather than a clone per closure.

A handle belongs to the scope that was current when it was made and is freed
when that scope is disposed. Creating one with no current scope panics. Outside
a scope, state is owned one of three ways: `OwnedSignal`, `OwnedTrigger`,
`OwnedStored` and `OwnedKeyedStore` free their value when they drop; `RootScope::new()` makes a
detached scope current for the rest of the block (tests start with
`let _root = RootScope::new();`); or `Scope::run` enters an existing one.

A long-lived scope keeps everything created in it until disposed, so state
that adds and removes items gives each item an `OwnedSignal` or a scope of its
own, or it grows without bound.

Scopes form a tree, and each has exactly one owner:

- `child_scope(f)` lives exactly as long as the current scope. Every
  `#[component]` runs in one, so a component lives as long as its caller.
- A `Scope` value disposes its scope when dropped. Control flow keeps each
  branch's scope in a `store` beside the child it built; `KeyedItems` and the
  dock keep one per entry in a map.
- A `ScopeContext` is a weak handle that owns nothing. Inside a computation the
  current scope is its execution scope, thrown away on every rerun;
  `owner_scope()` is the scope that made the computation, which is how a list
  keeps per-item scopes across its own reruns.

A computation may read a value another scope owns. If that scope is disposed
mid-flush, its readers are not woken by the freed value and are normally
disposed later in the same flush; one still alive that reads it panics.

## Choosing a primitive

| Need | Use |
| --- | --- |
| State that changes | `create_signal`; `.read_only()` to hand out a `ReadSignal` |
| A value a future computes | `create_async_memo`: re-runs and cancels as a memo would, reads as a `Ready<T>` |
| Data settled from outside (a host callback) that may not have arrived | `create_source`: a root whose readiness the boundaries see |
| An event with no value, or a change the graph cannot see (a buffer filled in place) | `create_trigger`: `notify` wakes what `track`ed it; never a `Signal<u64>` counter. Where the change is to state, make that state a signal |
| A prop that only asks when something changed, an event or a value | `Trackable`: a `Trigger`, `Signal`, `ReadSignal`, `Memo` or `Reader` converts into one (and into `Option<Trackable>`), or `Trackable::new`; read it with `track()` |
| A value derived from others | `create_memo`: lazy, cached, and an equal output wakes nothing |
| A prop's value read more than once | `Prop::memo`: the memo it was passed, or a constant, and a new memo only for a closure |
| A value every row of a list reads, whose source changes more often than it does | `create_linked_signal(..).read_only()`: a change to a memo's source has every reader checked, equal output or not. It is as of the last flush, so read it tracked, or in an event or a timer |
| State the user edits that resets when what it came from changes (a draft of a saved name) | `create_linked_signal`: a `Signal` that resets when its source returns something new, when effects next run (not at the write); never a signal seeded with `get_untracked` and an effect copying into it |
| Keep an existing node's property in step | `create_binding`: runs now, costs nothing if it reads nothing |
| A side effect, or work that needs the tree built around it (moving focus) | `create_effect`: queued, runs at the end of the entry |
| A side effect woken only by named inputs, or one that needs their last value | `create_effect_on(deps, run)`: `run` is untracked and gets `(&value, Option<&previous>)`; `create_effect_on_change` reads its deps at creation, skips the first run (a change before the first flush still runs it) and gets `&previous`. Either may run with `value == previous` when the deps changed and changed back before it ran (while paused). Never a `StoredCell` of the last value beside an effect |
| "Is this row the selected one?" across N rows | `create_selector`: wakes only the two rows whose answer flips |
| The same with several selected, or where the source says something of each of many rows (the cursors on a line) | `create_set_selector`, with a `HashSet` or a type that implements `Selection`; `Selector::of` reads what it says of one key |
| A struct whose fields change separately | `#[derive(Store)]`: a signal per field |
| A list whose rows bind to their own item | `KeyedStore`: a signal per item, one for the order, `reconcile` writes what differs |
| A sum, extreme, sort or filter of a `KeyedStore`'s items | its views (below), never a memo reading every item |
| Shared non-reactive state | `store`, or `StoredCell` for a `Copy` value |
| Keep a signal, memo or closure to read later | `Reader`, converted from any of them |

Reading and writing are the `Get` and `Set` traits, implemented by signals,
memos, stores, `Reader`, `Prop` and `Binding`; import them with the types. A
helper that only reads takes `impl Get<T>`; a field or prop that keeps
something to read is a `Reader<T>`, which a `Signal`, `ReadSignal` or `Memo`
converts into (`.into()`) and `Reader::new(closure)` computes. Hand out a
signal's read side as `.read_only()` only where the receiver must not write it;
inside one function, keep the one `Signal`. `set` skips a value equal to the
one held, so never compare before writing; `update` and `set_unconditionally`
always notify, except that a store's `update` writes each field back with
`set`. `get`/`with` subscribe the running
computation; the `_untracked` forms and `untrack(|| ...)` do not; `track()`
subscribes without reading, for a computation woken by a value it does not use.
Dependencies are rediscovered on every run, so a branch not taken unsubscribes.
One that read nothing, or only constants (`Memo::constant`), never runs again, and costs nothing once it ran.
A memo that builds on what it computed before takes it as an annotated argument,
`create_memo(move |previous: Option<&T>| ...)`, `None` on the first run.

### Keyed stores

`KeyedStore` writes one item at a time with `set(key, value)` (a new key goes
last), `remove(&key)` and `update(&key, |item| ..)`, which edits in place and
wakes the item's readers only if it changed; `arrange(keys)` puts the items in
another order, forgetting those left out, and `reconcile` writes a whole list.
Each key is there once. An item removed wakes its readers; its signal is freed
as the flush ends, so a row holding its handle reads the last value until it
goes, and an item put back before then keeps its signal. A reader that outlives
the item asks for it each time (`try_get`), and tracks `keys()` when it finds
none if the item may come back.
A memo that reads `get(&key)` for every key reruns over all of them when one
changes, so the store keeps derived views itself, told of every insert, update,
removal and reorder. Each is a memo that wakes only when its result changes:

- `sum_by(|item| ..)` applies each change's difference. Over floats the
  rounding error builds up until the view rebuilds.
- `max_by` and `min_by` are `None` for an empty store and cost O(log n) a
  write.
- `sorted_by_key` keeps `SortedItem`s, each a key and the closure's value
  (`sort`), by that value, ties in the store's order; `filter` keeps the keys
  that pass, in the store's order. Both find where the changed key goes in O(log n), but moving it within the key
  list is an O(n) memmove, and a write that leaves its result alone wakes
  nothing. A reorder re-sorts from the results they hold.

Each closure is given the key and the value (`sorted_by_key(|key, item| ..)`) of
the changed item only. Writes inside `batch` reach the views one by one while
they are few; past that a view is rebuilt once, when next read. A signal it reads is
tracked, and a change to one rebuilds the view from every item once, when next
read. A view belongs to the scope that made it, like a memo.

## When things run

A write changes the value at once, so a read right after it sees the new value,
and the memos over it are recomputed lazily when read. A write never runs an
effect. The effects it wakes are queued and run in exactly these places:

- when the outermost `Scope::run` or `ScopeContext::run` (an *entry*) ends;
  beui runs every event, timer, accessibility action and frame step in one,
  so a write in a click handler is visible in the same frame and to the next
  event;
- at `flush()`, which tests call after a write to check what an effect did;
- `ScopeContext::flush_owned` runs only one scope's subtree, which is how a
  node builds its own subtree during layout;
- when a zone with parked effects is entered (below).

A binding or a memo runs for the first time as it is made. What that run changes
of what it read, a signal or what a memo it read is computed from, wakes it
again like any later write.

`create_effect` and `create_binding` return an `Effect`, whose `dispose` stops
it before its scope goes; most callers drop it. Creating an effect, reading a
memo, disposing a scope and resuming one all leave effects queued. Effects queued outside any entry (a
write from a future or a host callback) call the waker set with `wake_with`
once, so a burst asks for one frame; beui's `Context::set_waker` sets it.

So code outside a beui event that writes and then expects an effect's result
without a `flush()` sees the old state.

Effects run for the first time in the order they were made. Effects woken by
one change run in no set order: a signal wakes its subscribers in slot order,
and a slot a gone subscriber freed is reused, so a newer effect can wake before
an older one, and wakes through a memo interleave with the signal's own. So
an effect never relies on another woken by the same change having run first;
work that must happen in order goes in one effect, or the later step reads
what it needs through a memo, which is recomputed when read.

## Zones

`enter_zone(zone)` enters a zone until its guard drops (zone 0 when none is).
An effect remembers the zone it was created in; woken outside it, it is parked
until that zone is entered again. beui gives each `Document` a zone and enters
it while the document is installed. That is what makes a signal safe to write
from anywhere on the UI thread: a write made while another document, or none,
is installed does not run this document's effects outside its frame. Each
document registers `wake_zone_with` with the `Context` showing it, which passes
it to the platform's `Waker`, so the window draws a frame without the writer
asking. A wake raised during a frame asks for another only if the zone still
has effects parked at its end.

## Pausing

A pausable scope (`Scope::detached().pausable()`) holds back the effects under
it while paused and runs each woken one once on `resume()`. An effect already
woken when it pauses still runs, so the write that hides a subtree reaches it
(an overlay inside closes). A `Kept` shown nowhere pauses its subtree this way, and
`kept_shown()` inside it is a memo of whether it shows (and every kept subtree around it), for what
the subtree holds outside itself and must let go while hidden (a dock it joined);
`Scope::pausable_effects()` pauses effects but not bindings, for `Loading`.

A scope opened under another (`Scope::detached()`, `Scope::new()`, a component's)
pauses with it, and what is created in it runs in the zone current then. So state
several views share and build on the first read (a cache an editor keeps of its
block's content) is made in a `SharedScope` its holder owns, never under the
reader that asked first: built there, its effects would wait while that reader is
paused, or its zone gone, and an async memo's next ask would never go out.
`SharedScope::run` builds under no scope and in no zone.

## Loading

Data that may not have arrived is a `Ready<T>` (`Result<T, Pending>`, with
`Pending::Loading` or `Pending::Failed(message)`), and a memo derives from it
with `?`: `create_memo(move || Ok(rows.get()?.len()))`. No `Option` or
`loaded: bool` sits beside the value
(projects/be3/decisions/loading_state_is_ready_and_waits_at_a_boundary.md).

Data that arrives later comes from one of two roots, never a
`Signal<Ready<T>>`:

- `create_async_memo(move || async move { ... })`: its closure runs tracked,
  like a memo, and returns the future that computes a `Ready<T>`; when what it
  read changes it runs again and drops (cancels) the future before. It reads
  `Err(Loading)` until the first answer, then keeps the last good answer while
  a newer one is on its way (`pending()` says so); a failure replaces it. Read
  like a memo, it asks again first if what it read changed, and a future whose
  answer is already there (a value held locally) lands at once, without a
  turn of the executor. The
  futures run on the spawner the host installs (`spawn_with`): a program's
  `Runner` polls them at the start of the frame after they are woken; an app
  runs them on be-sdk's executor instead, which its host calls answer on.
  A future spawned before any spawner takes it waits for the next one
  installed, so a document built before its runner starts still asks.
- `create_source::<T>()` (`OwnedSource` outside a scope): a value settled from
  outside the graph, by a host callback or a stream that keeps updating;
  whoever holds it calls `set`.

Whether a value is there is part of the graph: a root is pending (or failed)
while its value is, and a memo is pending while anything it read on its last
run is. That holds even for a memo that handles the pending value
(`rows.with(|rows| rows.as_ref().map_or(0, Vec::len))`): it counts as pending
until its source settles, and its readers wake when it starts or stops
waiting, as when its value changes. So a value and its node can disagree: a
memo returning `Err(Loading)` of its own accord over settled inputs is not
pending, and one returning `Ok` over a pending input is. Only the node's
readiness holds a boundary.

A read of a pending value outside a memo (in a binding, an effect, a `Prop`,
or a snapshot in a component body) registers it with the boundary that
handles it, for as long as the reading scope lives. Nothing registers inside
a memo; the memo is pending in turn, and whoever reads it registers.

`<Loading fallback={...}>` builds its content at once but hidden, shows the
fallback while anything read under it is pending, then reveals it and never
shows the fallback again, so a later reload updates in place.
`hold(source)` turns a `Ready<T>` into the last value it had
(`T::default()` before the first); a `Memo<Ready<T>>` handed to a `Prop<T>` is
held that way, so `<Text>{name}</Text>` takes one directly.

`<Errored fallback={...}>` shows its content, and its fallback instead while
something read under it has failed. A failure goes to the nearest `Errored`
above the read whether or not a `Loading` between them has revealed; only
with no `Errored` above it does it show in the nearest unrevealed `Loading`'s
fallback. The fallback gets `(message, boundary)`; `boundary.reset()` runs
again the async memos made under it and the failed ones the failures read
under it came from (through any memos between), and the content, kept
meanwhile, shows once nothing read under it has failed. A `Loading` that
revealed before the failure does not hide the content again while the retry
is on its way.

Traps:

- While hidden, the content's bindings, memos and control flow run, so the
  boundary sees every read; its effects wait until the reveal. A read that
  should hold the boundary belongs in a binding, a memo a binding reads, or
  the body, not only in an effect.
- A read outside the boundary (in `view` around `<Loaded>` instead of inside
  its content) does not hold it back.
- A value that will never arrive (a block the viewer cannot see) must settle
  its root, or it holds the boundary for ever.
- A boundary waits only for what is read under it, never for what was made or
  called there: a body that must hold its `<Loaded>` until a value arrives
  reads it, through the node that uses it. The one exception is an editor's
  own content: `editor.block_content()` reads whether it arrived where it is
  called, so asked for in a body under a `<Loaded>`, it holds that boundary
  however the editor reads it afterwards (in effects, callbacks, paintings).
  Called outside the boundary (in the root around `<Loaded>`, or while
  building state there), it holds nothing. `content_of` another block does
  not hold one either.
- A callback (`on_touched`, a button's `on_click`) is no read: it runs later,
  outside the scope, so what it reads holds nothing back.

## Blocks

An editor reads block content through a `ContentProjection` (`be_sdk_beui`):
`editor.block_content::<C>()` for its own block, `editor.content_of::<C>(block)`
for another. These are be-sdk-beui's signals over be-sdk's `LiveContent`, which
has none of its own (projects/be3/guides/blocks/apps.md); `Blocks` and `BlockList` do the same for the block graph. The app
framework pumps them at the top of every frame. A projection is a `Copy` handle
the `Editor` owns; one made outside an editor is an `OwnedContentProjection`.

A projection is a pure function of the content as the view sees it now, not of
the operations applied to it: with an edit in flight, the visible content is
rebuilt from the confirmed content plus pending edits and can move in ways no
single operation describes. It runs only when an operation touches what it
watches. On a `be-block-model` document, narrow it:
`field(object, FIELD)` watches one field, `ids(owner, LIST)` one list's order,
`object::<T>(id)` one object. For the objects of a list, `keyed(owner, LIST)` is
a `KeyedStore` of them, so an edit costs what it touches and its views keep an
order or a filter of them; `objects(owner, LIST)` is a memo of the whole list,
behind `Rc`s replaced only for the objects an edit touched, for a short list
read whole. Reading one field through
`root()` decodes the whole document. The checklist's rows each watch their own
item, so ticking one runs one row.

Writes go through `ContentProjection::operate`, which applies to the visible
content at once and queues the operation for the replica. It is dropped while
the block may not be edited and until the content has arrived, since an edit
against missing content would land in the wrong place. Graph queries
(`editor.blocks().blocks(query).signal()`) are `Ready` memos too.

An editor shows nothing it would correct a moment later: no empty or editable
view before the content arrives, no placeholder the next answer replaces. Each
`BeuiRoot::View` and `Preview` wraps its component in `<Loaded label="...">`,
the editor's `Loading` boundary, which waits on every projection, graph query
and `version_status()` read inside it: each is pending until the host has
answered. Something that loads later inside a
shown view (a folder being expanded) says so in its own place.

## beui integration

Nothing in a view takes `&mut Document`: `build` and every event lend the
document, where it lies, to the thread, and `with_document` gives it. Whoever holds it (inside
`with_document`, or in `Document`'s own code) runs what it was handed (a handler, a row's
cleanup) in `Document::lend`, since that may ask for the document too: asking while it is held
panics. Only the base elements and the structural
primitives (`show`, `dynamic`, `keyed`, `for_each`, `VirtualList`) touch
`Document`; everything above says what it wants through props.
[beui/core.md](beui/core.md) ("Writing views") covers slots, child types,
modifiers, value components and `ComponentRef` handles; the `view!` grammar is
`projects/be3/crates/beui-macros`, with each compile error the types enforce in a case
under `projects/be3/compile_fail/beui/`.

### No tracked reads in a component body

A component body runs once with nothing observing it, so a `get` or `with`
there would never update. In debug builds it panics, naming the type, even on a
`Prop` holding a plain value (the same component may later get a signal). Move
the read into a memo, binding or effect; pass the signal or memo on as the prop
itself; or use `get_untracked`/`untrack` for a deliberate snapshot. A helper
called from a body trips the same way. `Prop::map` runs at once on a plain
value, so a mapping that reads other signals is a closure in the tag
(`tab_stop={move || tab_stop.get() && !disabled.get()}`), or
`Prop::dynamic(..)` outside one.

### Props, bindings and controlled state

A `Prop<T>` takes a plain `T`, a signal or memo of one, or (as a tag's prop) a
closure computing one; the base components bind it with `create_binding`, so a
plain value costs nothing after it is set. Pass a memo to a prop as it is. A prop
left out of a tag takes its `#[prop(default = ...)]`, or else its type's
`AbsentProp` value: `None` for an `Option` (`Option<Prop<T>>` fixes absence at
build; `Prop<Option<T>>` can return to "unset" while alive, such as a `Frame`
width), empty for a `Callback` or `Children`, an owned signal of the default for
a `Binding`. Any other prop is required. `#[prop(required)]` requires a prop
whose type has an absent value anyway: a `Binding` with no sensible default
(what a `SegmentedControl` picks).

State a control both shows and changes is one `Binding<T>`, not a prop plus an
`on_change`. Left out, the component owns a signal seeded from its default;
given a `Signal<T>`, it reads and writes that; given `Binding::new(read, write)`,
it shows `read` and calls `write`, so a write the callback ignores changes
nothing on screen. React to a change by deriving from the signal, not by asking
for a callback. Reporting callbacks (`on_hover_change`, `on_focus_change`) take
a signal too.

Base-element state that the document can also change on its own - `focused`
on an `Interactive`, `open` on an overlay, `offset` on a scroll - is
edge-triggered: the node acts when the signal changes. Pair it with the
matching callback (`on_focus_change`, `on_dismiss`) and write the signal back,
or it goes stale and the next write of the value it already holds does
nothing. A `Selector` is the natural source of `focused` in a list.

### Children, render props and control flow

`view!` builds a tag's children *before* the tag's own body runs, so a subtree
passed as `Children` is already built when the parent starts. Anything that
must happen first - providing context, measuring a container - takes the
subtree as a render prop, marked `#[prop(children)]` so callers still write it
between the tags, and calls it afterwards: `Render<H, C>` (called once) or
`RenderFn<H, C>` (called again) when it hands its children an `H`, `Build<C>` or
`BuildFn<C>` when it hands them nothing. A render prop runs with the component
that *wrote* it installed, so its state and accessibility belong to the outer
component. A slot that hands a value names it like a closure argument,
`<Container>|size| <Card size /></Container>`, and naming one where none is
handed is an error; a `RenderFn` or `BuildFn` slot may run more than once, so
its body clones what it moves.

`Show` (with a `fallback` for when its value is `false` or `None`), `Match`
(the first `Case` that holds, built again only when another case comes to hold),
`Dynamic` (rebuild when its value changes to one
that differs), `Keyed` (rebuild when its `key` changes, update the rest through a
`ReadSignal`) and `ForEach` build no node of their own (except a host where one
node must go, or where `@test_id` or `@node_ref` names them): each fills its
place in its parent's slot (a run, or one child where it builds exactly one;
[beui/core.md](beui/core.md#writing-views)) and builds each child in a scope of
its own, disposed with the child. Given a `fallback`, `Dynamic` and `Keyed` take
an `Option` and show the fallback while it is `None`; `fallback=()` shows
nothing. Key a `ForEach` by identity, never by content: a key that changes with
an edit destroys the row's nodes and scope and loses its focus, caret and
measured text. With `key={|item: &T| item.id}` a row is kept while its item
changes and reads it through a signal; for items held in a `KeyedStore`, list
the keys and let each row read its own item from the store. A row may take its
`index: ReadSignal<usize>` after its item, in a `ForEach` or a `VirtualList` alike.
Code around a list that needs where a key sits or which nodes its row built makes a
`ForEachRef<K, NodeId>` (as it makes a `NodeRef`) and hands it to one list as `handle`
(`keys`, `index`/`index_of`, `nodes_of`, `key_of`, and `for_each_row` to walk the built
rows in order); a `VirtualList` places every key but holds nodes only for the rows it has
built. A lookup by key costs the same however long the list; a repeated key is known by its first
place and `nodes_of` gives every repeat's nodes. The list fills the handle through
`claim` (two lists sharing one is a debug assertion), and it is empty again once the list
is gone, unless a list built in its place has claimed it since (a `Dynamic` builds the new
branch before it drops the old). A `ForEach` fills it as it builds; a `VirtualList` gives the
keys as they change and its built rows once per flush natively, and at each layout pass on
the HTML core. Children are known to the handle by
`SlotChild::Node`: the node, for node children whatever parent places them.

### Context

`provide_context(value)` stores a value on the current scope by its type, and
`use_context::<T>()` finds the nearest. Component scopes follow the node tree
and a computation's execution scope is parented to its creator, so an effect
that builds a `Show` branch long after the first frame still sees what was
provided above it. Use a wrapper type per concern; two providers of a bare
`f32` collide. `narrower_than(width)` answers for the nearest `unstyled::container`; in
debug builds it panics with none, which usually means the children were built
in the caller's scope rather than inside the container's render prop.

### Nodes and scopes

A node belongs to the scope current when it was made, like an effect, and
disposing that scope removes it; a scope's nodes, effects and cleanups go
together. Code in `build`'s closure belongs to the document's root scope
(`Document::reactive_scope`). Anything that drops part of a view on its own
keeps a `Scope` for it and drops that.

The owning scope and the holding parent can differ: removing a node detaches
children owned by another live scope (what lets a `Portal` show a subtree built
elsewhere). Removal is
deferred: each node's cleanup queues its id with its document, which removes
them after each event, after layout and when `with_reactive_scope` returns, so
nothing leaves the arena mid-walk.

An effect that writes one node belongs to that node: `bind(node, || ...)`
creates it in the node's scope, so it stops when the node goes. A `NodeRef`
lets go of a removed node, so `try_get` finds nothing rather than a stale id.
