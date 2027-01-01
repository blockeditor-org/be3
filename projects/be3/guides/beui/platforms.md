# beui platforms

What runs underneath a beui program: the runner every platform shares, how
input is normalized, the clipboard, the share sheet, links, renderers, and what is particular to each
platform. How a program uses them is in projects/be3/guides/beui/programs.md.

## Where the code is

- projects/be3/crates/beui-runner: `Runner` (an `App`), `Layer`, the
  input intake (`intake.rs`), the `Renderer` trait and `environment`
  (`BEUI_PLATFORM`, `BEUI_RENDERER`, `BEUI_LAYERS`).
- projects/be3/crates/beui-host-window: picks a native platform, loads
  the renderer and stacks layers (`src/runner.rs`); projects/be3/crates/beui-host does the
  same for the web (`run_web`).
- projects/be3/crates/beui-platform-winit (desktop), beui-platform-web (+ beui-web-input,
  the browser's event mapping), beui-platform-android (with its Java in
  `android/`), beui-platform-drm (displays and libinput with no display
  server), be-lib-window-dummy (no screen: `:dev` and `BEUI_PLATFORM=headless`), and
  beui-platform-headless, beui's test harness (`testing`) on the dummy platform's window.
- projects/be3/crates/beui-renderer-wgpu: the one renderer.
- projects/be3/crates/be-lib-window-conformance: the cases every platform is held to
  (Conformance below), and beui-platform-web-conformance, the page that runs them on the web.
- projects/be3/crates/be-lib-window-services: what the desktops' platforms ask the system for
  alike, whichever event loop they run: a link opened (`links`), the local time zone
  (`time_zone`), being stopped (`stopping`), what the command line opens (`opened`) and running
  once (`instance`).
- projects/be3/crates/be-lib-window-system: the contract's types, which know nothing of beui:
  the clipboard (`clip`, `clipboard`), file picking and saving, `window` (`WindowState`,
  `Appearance` with its `Rgba` clear colour, `CursorPixels`, `WindowReports`, `Resize`), `app`
  (`Lifecycle`, `SafeArea`, `Setup`, `Waker`, `Frame`, and `App`, the program a platform runs,
  which beui's `Runner` is), `PlatformHandle` (what an app asks of the
  platform: the clipboard, files, the share sheet, a link opened, its windows' handles and sizes, a waker),
  `event` (`Event`, `Units`, `FileDrag`) and the touch cursor. beui's colours and images
  become its `Rgba` and `CursorPixels` only in beui-types' `From` impls
  (projects/be3/plans/beui_platforms_stand_alone.md).

A platform that runs an `App` (`be_lib_window_system::platform::Platform`: winit, the web,
Android, DRM, the dummy platform) knows nothing of beui: it hands the app `Event`s, asks it for frames, and answers it
through a `PlatformHandle`, whose `surface` the app loads its renderer on in `App::resumed`. A
`Surface` is a native window, one the OS takes back as it pleases (`Surface::Leased`,
Android's, which a renderer draws to only while its `SurfaceLease` lasts), a window no one sees
(`Surface::Offscreen`, the dummy platform's, which the runner treats as occluded) or a web canvas,
which the web platform makes in its element. beui's loader (`beui_runner::renderer::Load`)
returns a future: natively it is ready at once, on the web it waits for the GPU adapter, and
the runner polls it again only as its waker fires, running no frame until it loaded.
A program's `App` is `Runner::new(context, program)`, with its `main_window`, `layers` and
`load`.

## The runner

A platform owns the event loop and translates native input into `Event`s
for `App::event`. Everything a frame does is `Runner::frame`: it applies
window reports, normalizes input, runs the program, publishes accessibility,
and tells the platform's `PlatformHandle` what the program asked of the
window. `Frame::wait` is how long the platform may sleep (`None` until woken);
a platform frames only when an event arrived, something asked for a repaint,
or a `Waker` was woken.

**Window state.** What the program wants of its window is one
`be_lib_window_system::window::WindowState`, filled by the `Context` during the frame:
`requests` (`WindowRequests`, the same type an app sends its host: cursor,
pointer lock, back handling, keyboard wanted, intercepted keys, paste kinds,
IME area), `cursor_image`, `typed` and `appearance`. The runner calls
`show_window` only when it changed. One-off actions (copy, share, paste, file pick,
fullscreen, close) have calls of their own. `typed` counts frames that
delivered text, because typing moves the platform's own copy of a field (the
web's hidden textarea, Android's editable) even when the program rejects it;
those platforms resync their copy when the program's text changes.

**What a window has to see.** The main window's `Appearance::readiness` (a program's
`<Root ready=...>`) is `Nothing`, `Loading` or `Ready`; a further window shows as it opens. It is
`Nothing` until the program's first frame and `Ready` from then on for a program that says nothing
of it. While it is `Nothing` the runner runs the program's frames, which
count as seen so its apps draw, and presents none; the first presented after is whole, and a window
that was seen stays. What shows meanwhile is the platform's: winit shows its window only then (on
Wayland a window is there from its first buffer on), running its frames as they are due, since
Windows and macOS give a hidden window no redraws; Android's activity lets nothing be drawn over the
system's splash screen (`BeuiActivity.keepUnseen`), which is as light or dark as the system is;
under DRM the displays keep what they show. In a
browser nothing holds back the page's first paint for long (Chrome keeps the page before it only
within one origin, and until the first contentful paint or a timeout), so the page paints its
background at once and may say itself that it loads, until the canvas dispatches `beui-ready`, once
the program is `Ready`: that is why a program that shows its own bar says `Loading`. `beui-running`
comes before it, once the program can be asked things (`drive`), and a page whose program ends or
traps says so in a sentence, with a button to reload and the error below it.

**Windows.** `App::windows` lists every window the app has, main first (`WindowId::MAIN`) and
like any other: each an `AppWindow` with its placement, size, `WindowState` and
`WindowReports`. A platform gives each its surface and physical size by its id
(`PlatformHandle::surface`, `window_size`) and shows the ones it can at their placement. A
platform with displays hands the app `Displays` through `Setup`
(`PlatformHandle::provide`), and the runner then hosts windows `Placed`: each beui `Window`
opened at `displays.placement(id)` is listed, and its reports reach the program as
`WindowReport`s. The dummy platform opens such a window offscreen at its display's size,
scale and place (`Dummy::displays`, `BEUI_HEADLESS_DISPLAYS`, `Stepped::on_displays`). The
runner draws each window to its own surface, at its own scale and with its own damage, through a
renderer it makes on the main window's device (`Renderer::beside`) once the platform has the
surface; a lost device is replaced by the main window's renderer and the others are made again.
The fastest
display's refresh paces the frames, which draw them all, and a driver shoots any of them
(`drive shot FILE in WINDOW`).

**Top-level windows.** A platform that opens a window beside the main one whenever it is asked
(activities on Android) hands the app `TopLevels` through `Setup`, and the runner
then hosts windows `Placed`: a program opens one with
`<Window placement={top_level_placement()}>` (`beui::top_level_placement`, `None` where the
platform opens none, and a `Window` placed anywhere else is an overlay). Each has its own title
and icon (`Appearance`), safe area, back handling and other requests (`show_window`), accessibility tree
(`publish_accessibility`, `App::accessibility`), surface and renderer. The platform hears
`raise_window` for `WindowHandle::raise`, and keeps apart what can happen to one:
`App::suspended(window)` lets its surface go while the others draw on; `WindowReports::covered`
says what of its own edges is covered; and `WindowReport::Closed` says the person closed it. One
with no surface stays as it is and draws nothing. The dummy platform opens them too
(`Dummy::top_levels`, `BEUI_HEADLESS_TOP_LEVELS`), and in a test `Stepped::with_top_levels` does,
whose `simulate` covers, uncovers, focuses and closes one as the system would.

**Reports.** Each window reports `resized` (physical pixels), `scaled`, `moved` and
`fullscreen` through its `WindowReports`, which a platform may clone and keep. A window beside the main one tells the
program its scale as `WindowReport::Scaled`, which it is laid out at; one drawn finer or coarser
than it is laid out (an app region's, a panel in Space) reports `WindowReport::Rastered`. The runner applies reports at the
start of the next frame, resizing renderers and setting the context's pixels
per point before layout, so platforms never resize a renderer or pass a scale
themselves. Fullscreen goes both ways: the program asks with
`Windows::set_fullscreen`, and reads what the window did with
`Windows::fullscreen`.

**The time zone** is a report too, `WindowReports::utc_offset`: the seconds east of UTC now, which a
platform looks up each frame and which comes only when it changed (the person travelled, summer time
began). `beui::clock`'s `now()` and `today()` follow it, and whatever else reads
`reactive::utc_offset()`. An app has its host's. `beui_host_window::run` takes it in before the view
is built; a program that `run_program` is handed reads it from its first frame on.

**Cursors.** Under touch emulation the cursor is `CursorIcon::Touch`, a finger
circle defined in `be_lib_window_system::touch_cursor`. A platform with system cursors
(`PlatformHandle::has_system_cursors`) shows the system's for the window's icon; elsewhere
beui's are `beui_core::drawn_cursor::paint`'s icons
(projects/be3/decisions/our_own_cursors_where_we_draw_them.md). Mouse simulation and space
paint them themselves. For a platform without system cursors (DRM) the runner hands each
window's icon over as its `cursor_image`, drawn by the window's renderer at the window's
scale (`Renderer::cursor`, beui-host's `native::cursor_pixels`) once per icon and scale, so
the platform only shows images and needs no fonts. A custom `cursor_image` from the hovered
`Interactive` wins over its icon; winit and DRM show it, and it is not in the app protocol.

**Fitting a window to its content.** `<Window fit={Some(max)}>` takes
min(content, max): `Document::refit_windows` measures the content before
layout. An app view placed at its content's size is such a window
(projects/be3/crates/be-sdk-api/PROTOCOL.md, `child-placement.fit`).

**Accessibility** is kept described whether or not a program reads it
(projects/be3/decisions/accessibility_tree_always_built.md): one that starts to is
given the whole tree (`Runner::accessibility_requested`) and then what changes. On
the web none is given it (`beui-platform-web` publishes no tree), so there only a
driver reads it. A document redescribes only the nodes a change reached. Each
layout space (a scroll's content, a canvas) is a container node with the space's
transform, so scrolling changes one node.

**Closing and panics.** After the frame in which the program calls
`close_window`, `frame` returns `None` with `Runner::exited` set and the
platform stops (Android finishes its activity, the web closes the tab where
allowed, an app's frame tells its host it stopped). A window closed from outside
calls `Runner::os_close`; the web asks on `beforeunload`, where a refusal is
the browser's leave-the-page prompt. A panic in the program stops the runner
rather than unwinding through the event loop, and so does one in the renderer, as a
surface comes or goes too: the program hears `exiting`, and `Runner::outcome` returns
the panic as an error. Any other panic on Android's program thread aborts the process,
whose activity would stay with nothing to draw it.
A program that can survive a panic in one part catches it there.

**Being stopped.** The system ends the program itself (SIGTERM, SIGHUP, Ctrl+C, the end of a Windows
session) with `App::stopped(left)`, which can't be refused: `Program::stopped` answers whether it
closes itself within `left`, and the runner exits by then whatever it does; by default it exits at
once. Where a program doesn't come to it in time the process ends all the same
(be-lib-window-services' `stopping`). Android and the web say nothing as they end a program: it heard
`Lifecycle::Background` before.

**The threads a frame works on.** The runner tells the platform which they are and how long the last
frame worked (`PlatformHandle::frame_worked`), and Android gives them the cores and clocks that takes
(a `PerformanceHintManager` session, Android 12). They are the window's, and those of its own a
program says its frames wait for, with the longest each worked at one go (`Pacing::waits_for`).

## Unseen windows

A window nobody can see is `Runner::set_occluded`: its frames still run
(layout, paint, accessibility, a driver), but each one's output goes to
`Renderer::note`, which keeps what it damaged, and nothing is presented. The
headless platform is always occluded and draws only for a driver's `shot`.

`Context::pacing().seen()` tells the program whether the current frame will be drawn. A
shot makes an occluded window seen until it is taken, in the first frame whose
`Program::drawing` says nothing is still to draw. be-host passes `seen` to its
apps in each `DrawFrame`: an unseen app runs its frames without encoding them
(except previews, which others show as pictures), and when the host is seen
again it asks each such app for a full frame, which `drawing` waits for.

A window with no surface or no size (an Android surface between
`surfaceDestroyed` and the next) runs no frames, unless a layer paces them. The
runner drops the input that arrives meanwhile but keeps what ends something (a
lift or cancel, a key or button release, focus, the input method's events, a
cancelled back gesture) for the next frame that runs; a back gesture invoked
then is dropped, since it would go back from a page nobody saw. What it keeps
does not count as `has_events`, so a platform does not spin waiting.

## Input

A platform that runs an `App` hands it `Event`s (`be_lib_window_system::event`): an `Input` in
a window, in physical pixels at the scale the window was at, with the time it happened and the
wheel in lines, pages or pixels (`ScrollDelta`); a file drag (`FileDrag`, which never crosses the
app protocol: the app's host turns it into `drag-over`); or a window report. The runner reads
each as an `Incoming` in logical pixels by the scale it came with. What still pushes an
`Incoming` itself (DRM, headless, beui's layers, an app's own platform) gives an `Input` in
physical pixels, logical pixels or points (`Units`), with the time it happened if it knows it
(`Incoming::at`). The intake is the one place input becomes `Event`s, after the
program has taken what it routes itself (`Program::input`, offered each input
just before it becomes events, in the window contract's terms whoever made it: the window's
physical pixels at their scale to a point, with the timestamp the platform gave
it, if any); drive's
gestures, the on-screen keyboard and typed pastes push `Input` there too, so
they are normalized like a window's. At the start of each frame it converts to
points, stamps keys and buttons with the held modifiers, drops a held
modifier's repeats and control characters, turns the primary button into a
finger under touch emulation, holds `PointerGone` back while a button is held,
and releases modifiers when the keyboard is lost (`Input::Focus(false)` means
only the keyboard). Keys and `Keystroke` are projects/be3/guides/beui_keyboard.md.

It queues with `beui_types::input::enqueue`, the same rules an app's host
merges batches by: scrolls and zooms fold into the last of a run, and each
pointer is heard once per frame at its latest move, but an event between two
moves keeps both, so a click lands where it was made. An `Interactive` with
`every_sample` (the canvas's pen tool) sets
`WindowRequests::every_sample`, and then every move is kept and its `Drag`'s
`on_drag` runs per sample. The window asks with a frame's output, so the moves queued with the
press that turns it on are still merged: a component that must keep those asks
before the press.

A frame hears at most 64 keys, and no press that follows typing (`next_batch`): the rest waits
for the frames after it, so what a tool types at once shows as it goes and no frame, nor an app's
step, grows with it.

Each pointer is named by a `PointerId`: `Mouse`, each `Touch` finger (an XR controller's
laser is a touch, `is_controller`), `Pen`, and two the platforms never report: `Keyboard`, a
keyboard carrying a dragged item, and `Relayed`, a carry whose points another program or
window relays (a dock bar an app's grip moves across the app protocol).

Per-device behaviour that spans platforms:

- **Timestamps** (each `Event::Input`'s `at`, `Incoming::at`): the web, Android and DRM use
  the device's; winit stamps on arrival.
- **Prediction.** The web pushes `Input::Predicted` after a pressed move
  (`getPredictedEvents`), carried as `PointerPress::predicted`. The next sample
  replaces it, so draw it only as a transient tail; never store it.
- **Pinch** is an `Event::Zoom` everywhere: winit's `PinchGesture`, a
  Ctrl-wheel in Chrome and Firefox (`PINCH_SPEED` per pixel), Safari's
  `gesturechange`. The web prevents their default so the page never zooms.
- **Touchpad gestures** (`Input::Touchpad`: swipe, pinch, hold) come from
  libinput and winit (`touchpad.rs`; winit has no swipes) and go to the
  forwarding node under the pointer (a Wayland window in be-host-wayland); how far a pinch's
  fingers went together also moves the `PanZoom` there (`WheelInput::PinchMoved`).
- **Trackpad scrolling.** `Input::ScrollStarted` and `ScrollEnded` bracket
  fingers on the pad; between them a `Scroll` follows the fingers and may
  stretch, and the lift flings. A wheel with no start (a mouse) clamps at the
  ends. winit maps `MouseWheel` phases and on macOS drops the system's momentum
  (`wheel.rs`, [decision](../../decisions/beui_winit_drops_macos_scroll_momentum.md)).
  DRM brackets libinput's finger scrolls, which end with a zero. The browser
  reports no phases, so web wheel scrolls never stretch or fling.
- **Wheel notches.** A platform reports a mouse wheel in `ScrollDelta::Lines`,
  each `SCROLL_LINE` points; `Event::Scroll` and `PointerPhase::Scroll` keep the
  count as `notches`, so a forwarding node can hand on a wheel as a wheel.
- **Cancelling.** `Input::PointersCancelled` ends every press, touch and pen
  without a release, and cancels a pointer grab. winit and the web send it on
  losing focus; winit on Wayland also when the pointer leaves with a button
  held, because a compositor grab sends `wl_pointer.leave` and no release.
  The runner sends it as the program goes to the background, with a cancelled
  back gesture, on every platform.

## Clipboard and paste

A copy is a `Clip` (`beui-types/src/clip.rs`): representations of the same
content, richest first, each a format id and its data, or a `Render` that makes
the data only when a paste asks for it. Format ids and the be3 formats (types
in be-wasm-schema's encoding: `TextFragment`, `Blocks`, `CanvasItems`, `Files`)
are in `be-lib-ui-types/src/clipboard.rs`; standard ones keep their MIME type
(`text/plain`, `text/html`, `image/png`). An item names blocks only in its
`refs`, beside its bytes, which index them by position (a format's
`ClipFormat::refs` and `set_refs`; its data holds nil in their place, as for a `TextFragment`'s embeds), so whoever
carries a clip translates them without decoding it: be-host-blocks does for an
instance in a checkout on every path a clip crosses (a copy, a render on
request, a drag, a paste into a screen). `reactive::copy(Clip)` or
`Context::requests().copy` writes; `requests().watch_copies` hears every copy, and
`requests().read_clipboard` reads a format for the program itself;
be-host-wayland bridges the Wayland clipboard with these two.

A platform keeps the clip it last copied (`HeldClip`) and answers pastes from it
while it is still the clipboard's, so lazy representations and be3 formats
survive where the system clipboard cannot carry them. Windows knows by the
clipboard's sequence number and carries be3 formats as registered formats; the
web writes them as `web ` types where `ClipboardItem.supports` says so
(Chromium) and reads them from the async clipboard; X11 offers them as targets
of its selection and reads them from another program's; macOS knows by the
pasteboard's change count and writes them as pasteboard types, reverse-DNS UTIs
made from their format id (`org.be3.clip.blocks`); Android lists them among the
clip's description's MIME types and keeps them, base64, in its extras, with a
nonce of the copy that tells its clip from another's. A clip crosses Binder,
whose transactions stop near 1 MB, so text and extras share a budget of UTF-16
units: the text has first claim, beyond which it goes there cut short with a
notice (`clip::cut_short`), and formats that would overrun what it leaves are
left out (`clip::fitting`); both stay whole in the held clip, which answers
pastes in the program until the clipboard changes
(`beui-platform-android/src/clipboard.rs`, written without an emulator: only its
compiling is checked). An image is on Android's clipboard as a URI another app
serves: a paste that takes a PNG reads it off the UI thread (`BeuiImages`), one
at a time and for at most 20 seconds, decoding any other kind to a PNG of at
most 16 megapixels, a moving one to its first picture. Of several images only
the first is pasted. What is typed while one is read goes in before it. The
keyboard's own images (stickers, screenshots: `commitContent`) are read the same
way and come as an `Input::Paste`, unless another field has the focus by then;
it is told it may offer them where the window's `pastes` hold a PNG. One that
nothing takes, that is too large or that can't be read is told in a Toast; a
paste of plain text alone passes over an image. Only a paste reads the
clipboard: Android tells the person of each read, so nothing looks there to
decide what a menu shows. All of them hold an item's `ClipItem::stored` bytes,
refs and all. Elsewhere the plain text on the clipboard is compared with the
text written, as beui's HTML core does too (`page::copy` and `page::held`): a
`paste` event on a node answers from the held clip when its text matches. On the
system clipboard a platform puts the plain text and the PNG together where it
can: X11 (and Wayland, through XWayland) by owning the CLIPBOARD selection from
a thread of its own (`beui-platform-winit/src/clipboard/x11.rs`, INCR for large
data, handing the clip to a clipboard manager with SAVE_TARGETS when the program
closes), Windows as `CF_DIB` and a registered `PNG` beside the text, macOS as
`public.png` beside it; elsewhere the plain text, or a PNG when there is none.
Its Xvfb tests run where `Xvfb` is installed and skip with a message where it is
not, as on the build workers. The macOS code has no Mac to run on: only its
compiling is checked, and the rule it shares with Windows (`beside`) is tested.

A copy of what opens or signs in to something (a recovery phrase, a pairing code, a
credential) is a `Clip::secret`, which clipboard histories and cloud clipboards are asked
not to keep: a representation of its own (`formats::SECRET`) says so, under the name Linux
programs go by, and each platform says it as its system hears it (Windows's and macOS's
exclusions through arboard, Android's `IS_SENSITIVE`). A browser has no word for it. A page
that shows such a text calls `provide_secret_text`, and what is copied of the texts and
fields in it is secret.

Text inside beui has `\n` line breaks. Every read of plain text from a system
clipboard (each platform, the HTML core's `paste` event, be-host-wayland's
reads of a program's selection) goes through `clip::text_from_system`, which
turns `\r\n` and a lone `\r` into `\n`; on Windows a copy writes `\r\n`
(`clip::text_with_crlf`). `HeldClip::wrote` compares line breaks as `\n` on
both sides.

The focus reads the clipboard only by pasting. A paste travels the focus path as a
key does: `on_paste(node, formats, handler)` (or `OnPaste` around a view) listens
while the focus is on `node` or inside it, and of the listeners from the focus
outward the nearest whose `formats` (preferred first) hold the clip's gets the
`ClipItem` (`beui_core::paste`; on the web, the DOM `paste` event bubbling to the
nearest listener that takes it, `beui_core_html::paste`). A collection listens once
and pastes into its focused item (a tree's `pastes` and `on_paste` take its key). The
formats asked of the clipboard are every listener's on the path, nearest first, or
plain text for a focus with only `on_text`, which a text paste no listener takes
reaches as typing. A focus that types (`ime` and `on_text`: a text field) takes plain
text itself, after only its own node's listeners, so a field inside a listener for text
keeps the text pasted into it (on the web it stops such a paste, which the browser types). `request_paste` (a Paste menu) or Ctrl+V asks
`PlatformHandle::paste` for the first of them the clipboard holds; Ctrl+Shift+V
asks for plain text only. A listener that must tell a paste asked for from one typed (the
canvas, which puts the first where its menu was opened) reads `paste_asked`. The answer enters the intake as `Input::Paste`, after
earlier input; `Input::PastePiece`s before it, which the app protocol sends for
data over its message limit, are joined into it. Platforms that already deliver
Ctrl+V as a paste (`delivers_paste_shortcut`: the browser, an app's host) are not
asked again.

An `Interactive` with `clipboard_keys` (a terminal) takes Ctrl+C, V, X and A as
plain keys. This matters only on the web, which decides in `keydown` before the
program sees the key: it stops the browser's copy, paste and cut but lets
Ctrl+Shift+V make a `paste` event. A node that takes these keys and leaves
Ctrl+V unanswered gets no paste on the web.

## Share sheet

`reactive::share(Clip)` hands a clip to the platform's share sheet, and
`reactive::use_share_sheet()` says whether there is one: show a Share control
only while it is true. The native core keeps the clip until the end of the frame
(`Document::requests().share`, `Context::requests().share`, `FrameOutput::shared`), when the runner
calls `PlatformHandle::share`, where `has_share_sheet`, read each frame, says
there is a sheet. Call it from the press: the web shares only within a user
gesture, which the end of the press's frame still is. The web
(`beui-web-input/src/share.rs`, used by both cores) has one where
`navigator.share` is defined, and passes the clip's plain text as `url` when it
is one link (`clip::shared_link`), else as `text`; Android always has one, an
`ACTION_SEND` of the plain text through the system's chooser (`BeuiView.share`,
only compile-checked). Desktops and DRM have none, nor does beui inside an app
yet: the app protocol does not carry a share. The headless `Simulation` has one
when a test sets `share_sheet`, and keeps what was shared in `shared`.

## Links

`reactive::open_link(url)` has the platform open a web page where the person browses
(`PlatformHandle::open_link`), and a `Link` with an `href` does as it is pressed. Only `http` and
`https` addresses are opened: the runner refuses any other. Call it from the press, as the share sheet.
It says nothing back, but logs what kept the page from opening. A host that tells the person asks the
native core with a `LinkOpen` of its own (`Requests::open_link`), whose answer is `Unopened::Blocked`
where the browser kept a tab from it, which a click of the person's own opens, or
`Unopened::Failed` with why. The headless
`Simulation` keeps what was opened in `opened`, and answers what a test sets in `unopened`.

## What a program is opened with

`Event::Opened` (`be_lib_window_system::opened::Opened`) says that the program was opened with links,
files or a pressed notification of its own, as it starts or while it runs, and which window that came
to; a second start, which has none, may bring nothing. A program hears it in `Program::opened`, and what it
doesn't take its document hears (`reactive::on_opened`), from before it was listened for on too. An app of a
host hears none: its host does. Whatever hears it from the system (a thread, a page's listener, Java)
sends it with `opened::send`, and the platform that runs takes it from `Openings`:

- **Desktops**: the links and the files that exist among the arguments (`RunOptions::opened_by_arguments`, or
  `named` for a program that reads its own), and a second start's (One instance).
- **The web** (beui-web-input's `opened.rs`, for both web cores): the page's address where it has a fragment, as it
  starts and as it changes, and what the system asks the installed app to open (`launchQueue`). The
  address stays as it is. No files, which need `file_handlers` in the page's manifest.
- **Android** (`BeuiActivity.opened`): a `VIEW` intent's link, or its file, if it is a `content:` one: never a path, which
  another app could name of a file that only this one may read. A notification starts the activity-alias
  `com.be3.beui.OpenNotification` with `EXTRA_OPENS`: the program's manifest names the alias for its
  activity and doesn't export it, since any app can start the activity itself with extras of its own. An
  activity made again, or brought back from Recents, isn't opened again.

## One instance

A native program runs once for a directory if it asks to: `instance::claim(directory)` answers `Claim::First`, whose
`Instance` goes in `RunOptions`, or `Claim::Running`, whose `hand_over` gives the first what this start was
opened with, after which the program ends. The first raises its window and hears `Opened`. The claim is an
advisory lock on `instance.lock` there, which the OS drops when the program exits or crashes; the first listens on
localhost, and writes its port and a token to `instance`. Android and a browser have no second start.

## Files

A picked or dropped file (`FileSource`) lies where the platform left it: at a path, open, kept by the
page, or in memory. A program reads any of them by range with beui-host's `native::files`, and lets
go of it there.

## Renderers

Platforms name no renderer crate: they draw through a
`beui_runner::renderer::Renderer` that beui-host's loader returns, attached to
a raw window handle (`WindowSurface`) or made with its element
(`CanvasSurface`). The wgpu renderer splits into `Resources`, shared by every
target on one device, and a `Renderer` per target; give every window or panel
on a device a renderer over the same `Resources`, as be-sdk-beui-platform does
per app module, beui-layer-space for its panels and beui-platform-drm for its
displays. `Resources` holds Vello's pipelines, whose shaders take tens of milliseconds to
compile: the first renderer to draw makes them, and a view that opens later shares them. `Renderer::capture` reads the presented frame back for a screenshot.

A lost GPU: whoever opens a device takes its one lost callback with `beui_renderer_wgpu::watch_loss`, and hands the
`Lost` to `Resources::new` and to layers through `GpuSetup::lost`; install no second callback,
and ignore uncaptured errors once it is set (a lost device's calls all fail). While it is set a
renderer skips Vello, whose buffer uploads panic on a lost device, and being set it wakes the
window (`Lost::wakes`, which a renderer's `provide` asks for), as an idle one draws no frame to
find it in. Then a window, Android and
headless reopen the device (`Renderer::recover`) and set every layer up again on it, and the
program too (`Program::renderer_replaced`: be-host starts its root again on the new device,
which starts its instances again); the DRM session ends; the web canvas and apps stop drawing
(an app's lost device stays lost). `drive lose-gpu` destroys a renderer's device
(`Renderer::lose_device`, which a layer asks for with `Layer::take_device_loss`) to test it, and
says there is none to lose under the DRM session, whose platform opens the device. wgpu
reports a destroyed device only at its next poll, so a frame can still meet buffers with no
mapped range: overlays in `third-party/rust/fixups.bzl` make wgpu's `create_buffer_init` and
vello_gpu's staging writes skip rather than panic.

## Per platform

**Desktop (winit).** Retitles the window, shows custom cursor images, reads
clipboard images through arboard. `setup.get::<Arc<winit::window::Window>>()`
is the window. Input runs a frame as it arrives (`about_to_wait`), which the next
redraw presents; until that redraw, further input and due updates wait for it, which runs
a frame for them first (`presents.rs`), rather than each running a whole frame nobody sees:
on Windows a redraw (`WM_PAINT`) comes only once the message queue is empty, and a
1000 Hz mouse kept it waiting behind a frame per move. A minimised or covered window may get no
redraw. As a safeguard one that does not come holds input back at most `REDRAW_WAIT`, and a wake or
a close has its frame without it after as long. Minimised on Windows, a window keeps its last size:
winit passes on no size of 0 by 0. On Windows the event loop
holds the timer resolution at 1 ms (`timer_resolution.rs`), since timed waits otherwise
end on the 15.6 ms tick, past the deadline a frame waits for its apps until. Raw device events
(`device_event`) are listened to only while the pointer is locked, their one use: on Windows
each is a WM_INPUT per report of every mouse, which also kept the queue from emptying. winit does
not say what the main pointer is, so it is always a mouse, on a Windows tablet with only a touch
screen too. A resize is
answered with a frame at the new size at once, not at the next redraw. Until it shows, the system fills what the window grew by: on
X11 with the clear colour (`backdrop.rs` sets the window's background), on
Windows black or white, which winit cannot change (projects/be3/plans/deferred/winit_issues.md).
On Windows wgpu draws through Vulkan alone, which beui-layer-xr and
be-host-win32-capture are written against (projects/be3/plans/deferred/windows_vulkan_and_d3d12.md).

**Web.** `run_web(element_id, options, layers, program)`, which
beui-host-window's `run` calls in a browser (projects/be3/guides/beui/programs.md), draws with WebGPU, or
WebGL where there is none, into the element if it is a canvas or a canvas it
adds. Keys go through a hidden textarea, so paste and composition behave like
any input on the page. A press on the canvas, or a text field taking beui's
focus any other way, focuses that textarea; the on-screen keyboard opens only
within a user gesture. Pointer events push every one of
`getCoalescedEvents()`. The page's thread may never wait: a browser traps
`Atomics.wait` there, so a page module starts with `be_wasm_threads::initialize_page`
(`beui_start` does)
and anything that waits runs in a worker (projects/be3/guides/running/web.md, "Files and offline").
projects/be3/guides/running/web.md runs it.

**Android.** The activity extends `com.be3.beui.BeuiActivity`, whose
`BeuiView` is the surface and takes touches, keys, the soft keyboard's input
connection and AccessKit. It is a view so that TalkBack's touch exploration
reaches it as hover events, which NativeActivity's input queue never delivers
([decision](../../decisions/beui_android_uses_its_own_view.md)). The library
defines `#[unsafe(no_mangle)] fn android_main(program: AndroidApp)`, called on
a thread of its own, which runs `run_program` with `block_on`. It draws edge to edge: the window
is the whole surface, and the safe area is what its document keeps clear (core.md, Insets).
projects/be3/guides/running/android.md builds it.

Android's surface comes and goes with the screen (locking, switching apps). The
renderer is wrapped in `beui_runner::renderer::Leased`: `surfaceDestroyed`
revokes the surface's `SurfaceLease`, which waits only for a draw in progress,
never for a frame, and the renderer touches that surface no more. `BeuiView`
is a `SurfaceHolder.Callback2`, and runs `surfaceRedrawNeededAsync`'s
`drawingFinished` once a frame is presented on the new surface, so Android never
shows it blank or stale. The renderer keeps the frame it last drew, so that first one paints only what
changed since. `surfaceDestroyed` first waits up to 100 ms for the
runner to detach, so the swapchain goes before the surface (as EGL wants)
unless a long frame is running. The program goes on when its activity is closed, as
Back does, until Android ends the process; an activity opened again shows it where it was.

A top-level window is an activity of its own, `BeuiWindow`, which the program's manifest lists
with `documentLaunchMode="intoExisting"`: a document, so a card in Recents, whose intent names the window
(`beui-window:ID`), and whose name and icon follow the window's. Everything is one process, one
runner and one GPU device; an activity holds the view, surface, insets, keyboard, back gesture
and accessibility tree of its window, which every native call names (`activity.rs`'s `Shown`).
An activity stopped has no surface. One the system ended to save memory leaves its window open and is
made again when its card is pressed or the window raised; one the person closed, by its card or by
Back with nothing to go back to, closes its window. A card left by a process that ended starts the
program and goes. A file picker, a permission
(`BeuiActivity.askPermission`) and a share go to the activity in front (`on_front_activity`), and
what is the program's own to the main one (`on_activity`). Android may refuse a window opened while
the program is in the background: it counts as closed once the program is seen again.
Before API 26 Android
waits on `surfaceRedrawNeeded` on its UI thread, for at most a second.

A frame runs at once while none ran since the display last refreshed, and otherwise as it next
does, whatever asks for it: an animation, a finger's moves, an app's answer. Two in one refresh would
take the next one's. The runner asks the view for the next `Choreographer` callback after each frame
(`BeuiView.askRefresh`), which says when it was (`WindowReports::refreshed`, the time the frame is
drawn for) and how often the display refreshes now. At rest none is asked for.

**Missed frames.** Once what moved in a window, by itself or under a finger, is still, the runner
logs how many refreshes it had no new frame for, if any (`beui-runner/src/missed.rs`).

**Soft keyboards** take their room out of what the document is laid out in: on Android the inset
joins the safe area, following each frame of the keyboard's slide
(`WindowInsetsAnimation`), and a keyboard up when the window lost focus (the
phone locked) is shown again when it regains it; on the web the viewport asks for
`interactive-widget=resizes-content`. When that room shrinks while
the focus takes text, the document scrolls the focused field into what is
left. beui's own on-screen keyboard is projects/be3/guides/beui/space.md. How much of the room any of them
takes is told apart from the rest (`SafeArea::keyboard`, `Windows::keyboard_takes`), for what should be
as large as without one.

**Headless.** `be_lib_window_dummy::Dummy` runs an `App` on one offscreen window, paced as a
60 Hz display would be, which beui-host-window draws with `OffscreenSurface` or, without
`BEUI_RENDERER`, a renderer that draws nothing; it pins beui's wall clock itself when asked.
`be_lib_window_dummy::Simulation` is the window: a `PlatformHandle` with a clipboard, a share
sheet a test can turn on, links it only keeps, a time zone a test sets and a screen to go fullscreen into, and the only window a driver can
`resize`. beui's tests (beui-platform-headless's `testing`) drive a `Runner` on one directly,
with a renderer that draws nothing.

## Conformance

Every platform is held to one list of what comes out of the contract for the same input at its
OS side (`projects/be3/crates/be-lib-window-conformance`). `CASES` are a few cases, each of
`Step`s (a key, a pointer move, a press and release, a wheel notch, a link opened, another time zone,
a resize, the program opened with a link, and a stop and a close from outside) and the `Seen`s expected of them. A platform's test runs a `Recorder` (an `App` that
draws nothing) on the platform, puts each case's steps in at its OS side, and checks what the
`Record` saw. A difference between platforms is fixed in the platform, never by a case
expecting it: winit hands a key's text only as it goes down and never a control character, as
the web does.

`Seen` leaves out what differs but means the same: positions are logical pixels, rounded, and a
move to where the pointer already was is not seen; a scroll is its direction alone; focus,
modifiers, rests and leaves are not seen; and typed text is `Typed` whether it came on the key
(`Keystroke::text`, natively), alone (`Input::Text`) or as the input method's commit
(`ImeEvent::CommitText`, the web's hidden field). A resize is seen as the window's new size in
logical pixels, once it differs from the size it was made at.

- **winit under X11** (`the_window_contract_holds_under_x11` in beui-platform-winit) starts an
  Xvfb of its own (`xvfb.rs`, shared with the clipboard's tests), puts the steps in through
  XTEST, and resizes and closes the window as a window manager would. It runs in a process of its
  own, whose browser, time zone, second starts and signals are the test's (`unix.rs`). All the cases run in one
  window, the close last, as it ends the loop. Xvfb is not on the build server's workers, so
  there the test says it skipped; run it where Xvfb is installed (`apt install xvfb`, as on an
  agent's VM): `./scripts/buck build //projects/be3/crates/beui-platform-winit:test-harness
  --show-full-output`, then the binary it names with `the_window_contract_holds_under_x11`. A
  sysroot set of Xvfb was set aside: Xvfb runs `/usr/bin/xkbcomp` by a path compiled into it,
  which a sysroot cannot provide without rewriting the binary.
- **The web** (`//projects/be3/crates/beui-platform-web-conformance:web-test`, a `page_test`)
  starts the recorder on beui-platform-web in `web/index.html`, which puts each step in through
  page-test.mjs's `putInput`, trusted input from Playwright. A case with a step a page cannot do
  (the module's `steps` answers none for it: no page can close its tab) is skipped, and named
  as such.
- **The dummy platform** has no OS side for input: that comes from layers above the contract
  (drive). Its loop is held to the rest: links, the time zone, being opened and being stopped
  (`a_program_hears_where_it_is_what_opens_it_and_that_the_system_stops_it`).

A new case goes in `CASES`; a new kind of `Step` needs each platform's test to put it in.
Wayland in a nested compositor, and the cases not written yet, are in
projects/be3/plans/deferred/window_conformance.md.

## Displays under beui-platform-drm

`Drm` (offered with the loader that draws on its device in `RunOptions::platforms`, picked with
`BEUI_PLATFORM=drm`) drives the displays and input devices itself; the Linux
login session runs on it (projects/be3/guides/desktop/login_session.md). The main window is the
first display's (the main display), and each other shows the window the program opened there
(`WindowHosting::Placed`), at the display's size and scale; one with none is black.
The program gets the contract's `be_lib_window_system::display::Displays` handle through
`Setup` (and `beui_platform_drm::Screenshots`, the whole desktop as one picture) and opens
a `Window` at `displays.placement(id)` for each display past the first. The runner lists it in
`App::windows`, where the platform finds it, and hears its size, scale and place through its
`WindowReports`, but no placement, so a dock never reopens one; any other `Window` is an overlay.

The program's renderer draws each window, on the device it opens for the displays
(`OpensDevice`; be-host's `DisplayDevice`), into a picture of its own (`Surface::Pictured`,
beui-renderer-wgpu's `OffscreenSurface::pictured`), and hands it over with where it changed each
time it drew. The platform draws nothing but that picture and the cursor over it: each output
free to flip copies its window's picture to its next buffer (`screen.rs`), turned if the display
is, and tells the display where it changed since its last flip. A mirror shows the same picture
scaled to fit.

`DisplayConfig` arranges the displays: which are on the desktop, mirroring or
off (`DisplaySetup::used`), which is first (`main`), where each sits (`position`)
and their scales (see its doc comment, `plan.rs` and `layout.rs`). `Monitor`s list every
connected display, including those off or mirroring. Pointer input goes to the
window of the display under the pointer, in points, and a press focuses that
window. `Screenshots::take` reads every desktop display's last drawn picture
back (`Screen::capture`) and joins them into one (`screenshot.rs`). Tests make a `Displays` of their own with `Displays::new` and change
it with `set`.

**Screen input** (`screen_input.rs`, a `ScreenInput` handle through `Setup`): the program sets
walls and regions (`ScreenInput::set`) and hears what happened at each (`state`, `watch`); it
holds no policy of its own. A `Wall`, a stretch of a display's side, stops relative pointer motion
even where another display begins, and says whether the pointer rests `against` it and how far
motion that began there ran on past it (`pushed`, which only grows). A `Region` says whether the
pointer is in it and counts fingers landing in it; one that `captures_touch` takes a finger landing
in it until it lifts (`touch`, `lifts`, `lifted`), and the finger never reaches a window, not
even once the region goes while it is down. Every
finger landing anywhere is counted too (`touch_downs`). Absolute pointers (tablets) and a locked
pointer pass every wall. The logic is plain (`Input`), tested in `screen_input/tests/`.
