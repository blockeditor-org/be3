# beui programs

How a beui document becomes something that runs: a standalone program, the
layers stacked between it and the platform, the inspector, and a beui editor
inside an app. What a platform does underneath (the runner, input, clipboard,
renderers, Android, the web, DRM displays) is in projects/be3/guides/beui/platforms.md.

## A standalone program

A standalone program depends on beui-host-window as well as beui, and writes its
`main` once with `beui_host_window::main!`, which runs it natively and in a
browser alike:

```rust
beui_host_window::main! {
    async fn main() -> Result<(), Box<dyn std::error::Error>> {
        beui_host_window::run(RunOptions::default(), || {
            view! { <Root title="Counter"><Counter /></Root> }
        })
        .await
    }
}
```

`run` shows the document the closure builds. A program with its own
`beui::Program` (be-host's shell, a fixture program) runs it with
`run_program` instead, on the native core alone: `build` makes its document,
and `update`, its only required method, shows it each frame:

```rust
struct CounterProgram { document: Document }

impl Program for CounterProgram {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.document.show(context, rect);
    }
}
```

Natively the macro is `main`, which runs the body to its end, and `run` returns
once the window closes. In a browser it is the module's `beui_start(element_id)`
and `automate(words, timeout)`: `run` shows the program in that element, drawn
with wgpu on the native core (`?automation` stacks the drive layer, which
`automate` asks), and returns as it does natively, so `beui_start` rejects with
why a program stopped and its page says so. On the HTML core the program is the
page itself, and `run` returns once it runs (`automate` is the core's own). `web_program(entry = "src/main.rs")` in
projects/be3/buck/wasm/defs.bzl builds `main.rs` for the browser and gives it a page that
calls `beui_start("app")`. A library whose `android_main` the activity calls,
such as be-host's or the launcher's, runs `run_program` with `block_on`.

beui-demo is the full example: `./scripts/buck run //projects/be3/crates/beui-demo:native`
in a window, `:web` in a browser drawn with wgpu (http://127.0.0.1:8070) and
`:web-html` on the HTML core (http://127.0.0.1:8075), all from its `main.rs`.

### Root and the window's appearance

`build` takes a closure returning a `Root`, which is not a node: a document has
exactly one at the top, holding one child, and a node in its place does not
compile. Its props (`clear_color`, `title`, `system_bars`) are reactive and
become the window's `Appearance`: the runner clears to the colour wherever
nothing paints, so a program needs no frame filling the window; winit and the
web show the title (the web also colours the page body); Android colours its
bars from `system_bars`. `styled::Root` takes a `ColorRole` (`Background` by
default) and picks `system_bars` from the theme.

Holes are cut from the clear colour, not left by it: an `Embed` of a child
editor punches its rectangle. Documents drawn over another (the inspector, the
software keyboard) are made with `Document::new`, `enter` and `set_root`, have
no `Root`, and leave the window's appearance alone.

### Windows and the web

beui-host is the engine without a window: the document, the renderer, fonts,
the inspector, drive and the headless platform, enough for tests and embedded
hosts. The native runner (winit on the desktop, beui's own on Android), with the
space and XR layers, is beui-host-window's, which also stacks the drive layer
from beui-host; so an edit to winit, the space layer or XR rebuilds none of
beui-host's tests, nor those of the crates that reach the engine only through
beui-host. beui-host's
one feature, `web`, adds the browser runner, `beui_host::native::run_web`, which
beui-host-window's `run` calls there.

### RunOptions and the rest of Program

`beui_host_window::RunOptions` hold the program id and
starting size (the runner is handed them as the contract's `MainWindow`), where
`saving_preferences` keeps the program's preferences, what opens the program (`opened_by_arguments`, and the
`instance` of one that runs once: projects/be3/guides/beui/platforms.md), `device_extensions` for wgpu's Vulkan device (be-host imports
Wayland clients' buffers with them), and `platforms` the program offers beside
the native one, each with the loader of its renderer (such as `beui_platform_drm::Drm`) for `BEUI_PLATFORM` to pick
by name (`beui_runner::environment::choose`). `BEUI_RENDERER` and
`BEUI_LAYERS` pick the renderer and the layer stack the same way; the stacking
is `choose_platform` and `stack` in projects/be3/crates/beui-host-window/src/runner.rs.

A native program finds the directories for its data and logs with be-lib-directories
(`Directories::of(program)`, where its preferences are kept too), and plays PCM with
be-lib-audio-output (`Stream::open`).

`Program`'s other methods are optional. The ones with traps:

- `setup(&Setup)` runs once after the gpu exists. `setup.get::<GpuSetup>()` is
  the wgpu device, queue and format for a program that paints with the gpu
  itself (`draw_gpu`). `Setup`'s `Waker` can be woken from any thread and is how
  work finishing elsewhere asks for a frame; beui never polls.
- Async memos (`create_async_memo`) run on the runner's executor, which polls a
  woken future at the start of the next frame. `Runner::new` installs it as the
  thread's spawner, replacing any earlier runner's: with several runners on one
  thread the newest wins, and once it drops, futures queue until another is
  installed. An app's platform installs be-sdk's executor over it instead.
- `close_requested` may refuse a close (to ask about unsaved work, then call
  `Windows::close`). `stopped(left)` may not: the system stops the program, which answers whether it
  closes itself within `left` (projects/be3/guides/beui/platforms.md, Being stopped).
- `exiting` runs once, told whether a panic of the program's or a renderer that
  did not load ends it, while the GPU device and displays still exist; the
  program is dropped right after. Anything kept in a `thread_local!` has to be
  taken out here: the main thread's thread-locals are dropped after `main`
  returns, after the GPU is gone, and dropping GPU or reactive state there
  aborts the process. be-host's `Shell::exiting` takes down the compositor,
  app runtimes and displays this way.
- `lifecycle` hears `Background` (occluded, Android `onStop`, a hidden tab),
  `Foreground`, `Focused` and `NetworkChanged`. Where `Background` says that the
  process `may_end`, it may be killed as soon as `lifecycle` returns, so that is
  where unsaved work is put somewhere durable, within a second or so.
- `input(window, &Input)` takes the platform's input before beui makes the
  document's events of it: each `Input` in order, once, in its window's
  physical pixels, after the layers' (`Layer::input`) and drive's. What it takes (it
  answers true) no document hears, not even beui's own chords (the
  inspector's). It is for a program that routes its windows' input itself:
  be-host's root takes all of it, IME composition, raw touches and
  pens included. beui's on-screen keyboard keeps its own: a pointer over it, or
  pressed on it, is not offered (`SoftwareKeyboard::route`). A layer rewrites input for whatever is above it; this hook
  only takes it for the program. `file_drag(&FileDrag)` is its like for files
  dragged over the windows from outside them, which the root takes too.
- `busy`, `drawing` and `environment` are read only by a driver (below).

From inside a frame the program asks the window for things through `Context`:
`set_fullscreen`, `set_ime_area` for an input it draws itself,
`set_zoom_factor`, `close_window`, and `with_input`, which shows a document
only the input meant for it (how the inspector keeps the program's keys while
its own panel has the keyboard; projects/be3/guides/beui_keyboard.md, One input path).

The runner hands the document its events in one batch per frame. A press that
follows typing waits for the next frame, so text typed before a click reaches
the field it was typed into.

## Layers

A `beui_runner::Layer` is middleware between a platform and the program:
drive, space (projects/be3/guides/beui/space.md), xr and be-host's own. `Runner::layers` takes
the stack, the layer nearest the platform first. Input goes up the stack from
the platform to the program; the program's output and its calls on the
platform go down. The hooks, in frame order (each documented on the trait):

- `pace` blocks for a paced display (a headset) and gives the frame's time;
  `now` may change the time (`Context::clock`'s `stop` and `advance` stop and
  step the clock everyone then reads).
- `input` sees everything that arrived for the frame, bottom first, and may
  rewrite, drop or add entries, name each pointer event's window, and push
  `WindowReport`s. `keyboard_attached` then overrides whether a keyboard is
  attached.
- `output`, top first, gets a `Shown`: what the layers above left of the
  program's windows and requests. What the bottom layer leaves is what the
  platform shows (`Runner::shown_window`).
- `framed` may ask for the next frame sooner; `wants_sight`, `wants_capture`
  and `captured` get pixels back from the renderer.
- `up` and `down` map points between the windows below and above the layer;
  `LayerFrame::below` and `above` map through the rest of the stack to the
  platform and the program.
- The services (`copy`, `paste`, `pick_file`, `show_window`, `resize`,
  `publish_accessibility`, ...) are handed the `PlatformHandle` below and
  forward to it by default, so a layer may answer a request itself or change it.

`LayerFrame` also carries the `LayerView` (platform window size, scale, time),
the `Context`, the `Program` (for `busy`, `drawing` and the rest) and `close()`.

A layer that opens the program's windows sets `WindowHosting::Any` in `attach`.
The main window's size is then the one the layer reports, the program gets no
safe area, and a wgpu layer draws each window into a texture and composites
them through a `Drawing` (`beui::native::drawing`). beui-platform-drm under
such a layer shows the main window on its first display.

## Drivers

A driver is the layer `beui_layer_drive::Drive`; projects/be3/guides/running/drive.md covers
its commands, taps and sessions. The native run functions stack one where
`BEUI_LAYERS` names `drive` and serve it on `BEUI_DRIVE_SOCKET`;
`environment::drive_taps` works out a tap under each other layer
(`drive,space,drive`). be-host's web build stacks one its `automate` export
feeds. What a driver relies on from beui:

- Each frame's output says what changed of the accessibility tree
  (`FrameOutput::accessibility_tree`). Whoever reads the tree whole keeps it itself
  (`AccessibilityDump::follow`): the driver, and a test harness. A program keeps none.
- Its input commands become `Incoming`s already in points, skipping the
  platform's intake (`beui_core::input::typing` names the keys); a tap under
  another layer sends physical pixels, as a platform does.
- It steps a stopped clock in `now` and answers in `framed` once a frame asks
  for no other and `Program::busy` is false.
- It acts on the window only through the `PlatformHandle` below its lowest
  tap: `resize` works only on the headless window.

A shot of an occluded window waits for `Program::drawing` to say nothing is
left to draw (projects/be3/guides/beui/platforms.md, Unseen windows).

## The inspector and the simulation tools

Ctrl+Shift+I in a standalone window opens the inspector (projects/be3/crates/beui-inspector).
Its document is a `Docking` (projects/be3/guides/beui/docking.md) whose tabs are the tools
(Beui, Comp, A11y, Perf, Sim, Drag) and the inspected program, an `Embed` the
program's document is laid out in, so tools can be docked beside, under or
floating, and on a narrow window the dock stacks
([decision](../../decisions/beui_inspector_tools_are_dock_tabs.md)). The tree
tools pin a Pick toggle and every tool pins Close to the dock's bar.

- **Drawing order.** `InspectorTools` shows the inspector first, so the
  Program tab's rectangle is this frame's, sets its layers aside
  (`Context::set_aside`), shows the program in that rectangle, then puts the
  inspector's layers back on top (`put_back`). The Program tab is therefore
  `see_through`, and the pointer is kept from the program while over one of
  the inspector's overlays.
- **Whose inspector.** The chords (Ctrl+Shift+I, C, M, F) belong to the
  innermost document with the keyboard; while focus is on a node that forwards
  keys (be-host's app region) they go to that app. A document with no main
  window (`Context::windows().shows_main()` false: an app) gets an
  inspector with no Program tab, drawn over the right edge of the window that
  has the keyboard.
- **Drag** lists what the program's drag board carries and every fixed place it
  can land in (each `Rest`, from `Board::inspect`), the chosen one marked, and
  while it shows draws them over the program: each rest outlined, each zone
  shaded, the chosen place filled and where the item draws.
- **Comp** lists the `#[component]`s that built the tree: each records its name
  against the node it returns, so components returning the same node nest.
- **Perf** charts the last `SAMPLE_CAPACITY` frames the document measured
  (`PerformanceSnapshot::frames`, each numbered by its tracker) as a styled
  `BarChart`, each bar stacked by phase against a line at one 60 Hz frame. The
  frame pointed at is told of under it, else the one clicked or reached by the
  keys, which stays told of as frames arrive until Escape lets it go, else the
  newest; Pause keeps the frames shown while the document goes on measuring,
  and Reset samples resumes.
- **Keys.** Ctrl+Shift+C picks a node; Ctrl+Shift+F moves the keyboard into the
  panel and back, Escape returns it.

The Sim tab's tools work inside `Document::show`, so they behave the same in a
standalone window and in an app:

- **Emulate touch with mouse** turns mouse presses into touches
  (`Context::simulation().touch_emulation()`). **Simulate mouse with touch** turns the shown
  rectangle into a trackpad with a button strip, trimmed off the bottom of the
  layout rectangle.
- **Responsive design mode** (Ctrl+Shift+M) lays the document out in a
  simulated screen of a chosen size and zoom, with `Context::scaled` and
  `clipped`. Its state lives in the `Context`, so it stays after the inspector
  closes. Every mapping is a pure scale, which a program that places surfaces
  outside `Document::show` relies on through `Context::simulation().screen_scale()` (be-host
  does, for app surfaces).
- **Back gesture** plays Android's back gesture through `Document::back`, as
  the Android runner does, so a `BackSlide` can be tried without a phone.
- **Filters** (blur, contrast, colour vision) are `Context::apply_filter`: a
  `Group::Filter` around everything painted since the innermost `clipped` or
  `scaled`, drawn by the wgpu renderer (projects/be3/crates/beui-renderer-wgpu/src/filter.rs)
  into a scene texture and composited, so anything the document paints, an
  app's pane included, is filtered. A blur grows the damage by its reach
  (`Prepared::widen`); a filter that changes damages only its region. The
  inspector applies it after the screen reader's outline and before its
  readout, so the outline blurs and the words stay readable.
- **Simulate a screen reader** walks the AccessKit tree the document publishes
  and acts only through `Context::accessibility().action`, as a platform reader
  does; a control announced as a bare role has no name. While it is on the
  document gets no pointer input directly. Its commands hold Alt (walk, jump,
  activate, adjust, scroll, repeat), touch has the usual flicks and double tap,
  and the same commands are buttons in the panel. The readout is a fixed strip
  at the bottom ([decision](../../decisions/beui_screen_reader_readout_is_a_fixed_strip.md)).

## beui in an app

A beui editor implements `be_sdk_beui::BeuiRoot`, whose `View` (and the other
views the host asks for) are trait components, and registers with
`be_sdk_beui::beui_app!(Root, "../manifest.json")`. The type holds no state:
the framework builds the view once and keeps it. projects/be3/crates/be-app-example-counter
is the reference; projects/be3/guides/adding_an_app.md covers the manifest, creation, the
host connection and asking the host.

An app module is one beui program, with one `Document` and one `Context`:
every region the host shows of every instance (a frame, a preview, artifact
settings) is one of its windows, opened by be-sdk-beui from
be-sdk-beui-platform-api's `Views` handle, so an editor only writes
`View(editor)`. The app depends on beui alone; the host supplies input, fonts,
clipboard, rendering and the frame rectangle.

`View` returns the editor's own `Root`, whose `clear_color` the surface is
cleared to; the protocol carries no title. A preview, drawn over something of
the host's, is rooted in a transparent `Root`; an app dialog in `Surface`, like every floating panel.

`Editor` carries everything the instance was given:

- Block content arrives through a `ContentProjection`
  (`editor.content_signal::<C>(block)`, then `field`, `project`, `operate`). The
  framework pumps every projection once at the top of the frame, and reads
  track, so memos rerun when content changes (projects/be3/guides/reactive.md, Blocks).
- A request the host answers is an `Asked` future; `editor.then(asked, f)` runs
  `f` with the answer unless the asking scope has gone.
- What the host sends unasked (drags, file drops, audio, history, focus,
  placement, peers) arrives at the top of the next frame as signals on
  `Editor`.
- Work on another thread takes its `Waker` from `editor.woken()`, whose `Trigger`
  notifies once the work has woken the editor.

`BeuiRoot::create_block`, an `async fn`, makes a block of one of the manifest's
templates, out of sight (projects/be3/guides/apps/editor.md, Making a new block).

An app's `Window` (a dock's floating window) is an overlay inside its region's
window, except where the host shows windows as its own (the screen request's
`windows`; projects/be3/guides/apps/framework.md, Windows): then each becomes a host-placed view.
The root floats those over the view that opened them (be-sdk-root's `floating`,
through be-sdk-window-stack). be-sdk-beui places the
children laid out in a window on that window's region.
