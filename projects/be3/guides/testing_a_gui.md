# Testing a GUI

GUI tests run headless: no window, no input devices, no server. A test builds an editor,
drives it as a person would, and checks what the block became and what the editor painted.
They are fast enough to run in `./scripts/verify`.

There are four kinds, by what they host:

- an editor alone, against a fake host (sections 2 to 5): be-sdk-test's `BeuiTest`;
- a beui document that is not an editor, such as a beui-demo page: be-sdk-test's
  `DocumentTest` (4, "Documents that are not editors");
- be-host itself with real apps in it, for what happens between editors (6):
  projects/be3/crates/be-host-tests;
- a screen that must behave the same on beui's native and HTML cores (7): projects/be3/crates/beui-tests.

## 1. What a GUI test looks at

- **The block.** An editor turns gestures into operations, so assert on the content those
  operations produced.
- **The painting**, as a snapshot (4): one frame or a recording of several. It catches what an
  assertion on the block cannot: a control that vanished, a panel that lost its contents, a
  colour that changed.

Don't assert on coordinates, widget sizes or the order of the accessibility tree: they change
whenever anyone touches a layout and say nothing about whether the editor works
(projects/be3/decisions/gui_tests_check_the_block_and_the_painting.md).

## 2. Give the widgets test ids

Tests name widgets by a test id, not by their label, so renaming a button or moving it to a
sidebar leaves the tests alone:

    <Button label="Add task" @test_id={"checklist.add"} on_click={add} />

The id goes on the node's accessibility node, which is how be-sdk-test, `drive` and the host
tests find it. The convention is `<editor>.<what it does>`, keyed for repeated items by
whatever the block keys them by (`checklist.item.{id}.done`, with the item's `ObjectId`), not
by drawing order.

An id counts only on a node in the tree: a copy hidden by a `Show`, a dock panel not shown or a
closed overlay does not. Two nodes in the tree with one id fail any test that asks for it, so a
control drawn in two places gives each copy its own id.

What has no id of its own (a menu's row, a dock tab's title) a test finds by its text with
`find_text(document, root, text, Match::Exact)` or `Match::Contains` (beui's
`native::testing`, in be-sdk-test's prelude), which finds only text that is laid out. beui's
tests and the space layer's share their dock and pan-zoom fixtures there too (`windowed_dock`,
`dock_tab`, `PanZoomStage`, `build_node`).

## 3. Write the test

Tests live in the editor's crate, one test per file under `src/tests/`
(`./scripts/verify` splits them), and import `be_sdk_test::prelude::*`.

    let mut test = BeuiTest::<ChecklistRoot>::editing(Uuid::new_v4());
    test.hold(None, ChecklistContent::default());
    test.run();

    test.click("checklist.draft");
    test.type_text("buy milk");
    test.click("checklist.add");

    let items = test.content::<ChecklistContent>(None);
    assert_eq!(items.root().items[0].text, "buy milk");
    test.snapshot("adding_an_item_puts_it_on_the_list");

`BeuiTest` is the host: it runs the editor through the app's own session (`be_sdk::headless`)
over a be-wasm-ops connection encoded as on the wire, so a key the protocol cannot carry never
reaches the editor and a call the app refuses fails the test. It holds each block's content
(`hold`), applies the editor's operations and sends them back as the host would, and keeps what
else the app sent (the `take_*` methods). It drops what an editor that may only view a block sends,
as the host does: whether it may edit is `test.host().set_editable` for its own block, and
for another the access it was added with (`add_block`). Why it is a fake, and what it costs less
than the real host: projects/be3/decisions/editor_tests_run_on_a_fake_host.md. Give it host-side state (a top bar, a drag) through
its own calls (`with_top_bar`, `drag_block`): setting it on `test.host()` directly
skips the protocol, and the session overwrites it on the next frame. `drag_files` drags files
over the editor as files dragged in from outside the window, each a name and its bytes, at a
point in the view's points: hovers (`dropped` false) and the drop are separate calls, as the host
sends them, and a drop need not follow a hover at its point (drive's `drop` jumps there).

A hosted block's two sides (projects/be3/guides/blocks/hosted.md) each have an opening: `BeuiTest::hosting`
runs the app's host component, with no screen, and `BeuiTest::joined` its editor as a Join
member, with no content. `hear_member` and `hear_channel` speak to each as be-host does, and
`take_block_commands` reads what they tell (`tell-member`, `tell-host`). be-app-gem-hunt's tests
use both.

`BeuiTest` has no hosted or floated window for an editor's main view (`module.window(view.id)` is
none), so sizing a view to its content (`ViewWindow`'s `fit_window_to`) cannot be unit tested there. Cover it with a host test that opens the
window, and with `stress`.

### Gestures

Both harnesses, `BeuiTest` and `DocumentTest`, are a `Gui` (beui-platform-headless's
`testing::Gui`, in `be_sdk_test::prelude` with `Snapshots`): gestures, reading by test id
(`shown`, `label`, `rect_of`, `point_of`, `reveal`, ...) and settling are written once there,
and a harness supplies its document, the tree of its last frame, how a gesture reaches the
program, one frame (`run`) and its clock. A fixture of a test's own that derefs to a harness
says `impl Wraps for Fixture {}` to be one too.

- A gesture paints the frames that take it before it returns, so what it caused is in
  `shown()`, `label()` and the model at once. `run()` paints one more frame. `BeuiTest`'s input
  that is no drive gesture (`pen`, `eraser`, `predict`, `host_key`, `host_tap`,
  `hold_modifiers`) paints its own frame too; to give several in one frame, as a device that
  coalesces its pen samples does, give them inside `in_one_frame(|test| ...)`.
- Typing goes to what has focus, so click a text field first.
- `click()` first scrolls a target that a scroll hides or cuts into view, as a person would,
  so a test need not know how much fits on screen. It panics when no node has that id: usually
  one never given an id, or a row a virtualized list has not built.
- Gestures are drive's commands (`plan` and `Gestures` in projects/be3/crates/beui-layer-drive), and a
  failure prints the steps as `drive` commands. The pointer stays where the last gesture left
  it, as in drive, so a painting after a click shows the clicked control hovered. After a
  `tap`, keep touching: a mouse arriving after a finger can change what a phone layout shows.
- A phone is a small window pointed at by finger (`MainPointer::Coarse`): `BeuiTest::set_size` to a
  phone's size and `HostTest::become_a_phone("390x844")` say both, a drive `resize` only the size.

### Waiting and time

- Work on another thread races the frame: a snapshot after a few `run()`s passes on an idle
  machine and fails under load. `settle_until(what, predicate)` paints until the predicate
  holds, waking on the editor's `Waker` or requested delay; work that lands without waking the
  editor stalls it until the deadline, as it would in be-host.
- `settle()` paints until a frame stops asking for another at once and nothing woke the
  program while it ran, so an async answer that lands as a frame ends is drawn. Call it before
  a snapshot of something that animates in.
- A `be_host_stack` reply (a served command's answer, a listing, members) reaches its callback
  only while the stack's updates are taken. A test that blocks on a channel the callback sends
  on (`recv()`) takes none, so it hangs: loop on
  `be_host_stack::take_updates_or_wait(what, || received())`, which takes them and waits for
  the worker to hand over more until `received` holds.
- The editor's clock (`timer::now()`) is the harness's: each frame is one frame interval
  later, so an animation lands on the same frame everywhere. `advance(by)` moves it on and
  delivers queued host calls without painting; the next `run()` or gesture paints the frame
  that takes them.
- The date and time of day are pinned too, to `beui_core::timer::TEST_WALL_CLOCK`: editors
  read `be_sdk_beui::wall_clock()` and beui `beui::reactive::wall_clock()`, never
  `SystemTime::now()`, which would paint differently every run.

### What a panel would flash

`HostTest::settles_at_once(GESTURE, |host| …)` does a gesture under a stopped clock and `step on`,
and fails on anything `drive epaper` reports of it (projects/be3/guides/running/drive.md): a place
drawn twice, a state drawn and replaced, ink behind the pen or missing; and on a gesture that
changes nothing. It runs on the e-paper tablet
(`Options::epaper` and `Options::gpu`; `epaper(seed)` in projects/be3/crates/be-host-tests), which
animates nothing: elsewhere every frame of an animation is a report. The failure names the gesture,
the frames and the areas, and `stress NAME --repeat 1 --apart` keeps a picture of each under
target/stress. Add a gesture to the test of the work it belongs to (`work_in_a_text` and its
neighbours in projects/be3/crates/be-host-tests/src/tests.rs), which a thorough test repeats under
several seeds.

### The region

The region is 800×600 points at scale 1; `with_size`, `with_scale_factor` and `set_raster`
change it (a phone, a high-density screen, a VR panel drawn finer than it is laid out). A test finds the camera of a `PanZoom` by its node (`document.api::<Camera>`), as the canvas's
`camera(&editor)` does. `beui_app!` implements `AppEditor` for each root it names (`a | b => Root`
for one root two editors share), which tells the harness the app's manifest and the root's editors
in it. A root a test defines for itself becomes an
editor of a bare test manifest with `be_sdk_test::test_editor!(Root)`.

## 4. Snapshots of the painting

`snapshot(name)` writes what the editor painted to `snapshots/<name>.paint` beside the crate's
Cargo.toml: the shapes and glyphs beui's renderer would hand the GPU, each glyph with its own
coverage image, compressed to a few kilobytes and compared exactly
(projects/be3/decisions/paint_snapshots_instead_of_screenshots.md). `record()` keeps the current frame, and
`snapshot` then writes every kept frame, so a test can show how the editor got somewhere.
`snapshot_looks(name)` writes a page once more in a light theme, on e-paper, on a phone and with large
text.
A host test's `record_frame()` keeps the next frame as it is, without settling
(`--no-settle paint`), for frames stepped one at a time. Turn on `step on` first (with the clock
stopped, as host tests start): each command then runs only its own frames, and each frame starts
once the apps and the block store have done what the last one set off (projects/be3/guides/running/drive.md,
The clock, which gives the measured rates); without it, which frame takes in what a thread did
depends on how soon the next command came. Check a recording of single steps under `stress`
before trusting it. Leave it off in a test with another device that needs this one between
commands.
Every frame is compared, so keep recordings to the frames that say something.

- A painting never holds glyph atlases, so text an earlier frame drew cannot change it. Text
  that varies in the captured frame (a uuid, a temp path, the time) does: keep it out of the
  frame.
- What a beui `Drawing` draws (an app's surface, a 3D scene) never reaches the painter: the
  painting keeps the region and nothing inside it, so assert on the block instead.
- A frame is tidied before it is kept (beui-paint-format's `Frame::tidy`): what paints no pixel
  (a shape under a later opaque rect or over its own colour, a clip that cuts nothing) is
  dropped or made plain, so a change only those see leaves the painting's bytes alone. So what an
  open menu or dialog covers is not in a painting of it: paint what lies under it without it. Tidying
  must never change a pixel `rasterize` (beui-paint-raster) paints.
- A painting holds what beui drew as beui drew it: rects, glyphs, paths (`Content::Path`, placed
  in points, filled or stroked), groups and fades, and meshes only for what was drawn as
  triangles (images, colour glyphs, lines, a 3D scene's panels).
- The format is beui-paint-format's types as CBOR. Grow it by adding (a variant, or a field that
  skips its default) so existing paintings keep their bytes; renaming, removing or reshaping a
  field bumps `VERSION` (beui-paint-snapshot's format.rs) and verify rewrites every painting.

### Out of bounds

`snapshot` and `record` also fail on what the frame shows out of bounds (beui-core's
`Document::overflows`): a node cut off by a clip that no scroll or pannable canvas can move it
out from under, text drawn outside its box, or an outline (a focus ring) cut by a clip while
its frame shows whole. A clip is checked moved by the `translate` of the frames between it and
the node, so something sliding under a clip (a swiped toast, a page going back) is in motion,
not cut off. Each line names the node, its nearest ancestor with a test id and both
rectangles. Fix the layout, not the test: wrap or ellipsize the text, let the row shrink
(`<ListItem shrink=1.0>`), scroll it, or put padding inside the scroll or around it
(which it takes as insets) so a ring at its edge has room. beui-demo's
`tabbing_through_every_page_shows_each_focus_ring_whole` checks every page's focus rings.

### Accepting and reviewing paintings

- `./scripts/verify` accepts new and changed paintings, fails on one a test names but never
  wrote, and deletes paintings no test compared (`--check` fails instead). CI on a pull request
  does the same and pushes what it wrote. A test's paintings are at a fixed path in buck-out,
  so one that did not run leaves an earlier build's there: when the build fails, verify accepts
  only the paintings of tests whose compare ran in it, by the event log, and names the rest it
  left as they are, to accept once a build succeeds (projects/monorepo/crates/be-tool-verify's failures.rs). A test that did not run fails the
  build, so verify fails too.
- verify and `./scripts/test --update` accept a painting the same way (projects/monorepo/crates/be-lib-snapshot-accept):
  only while `snapshots/` still holds the painting its test compared with. One edited or accepted
  since is stale: it is left as it is, named, and the command fails, so run it again.
- Under verify and `./scripts/test --update` a test never reads its accepted painting: it writes
  what it painted (`MADE_SNAPSHOTS`), and an action after it compares that with `snapshots/`
  (projects/monorepo/guides/buck2.md, Snapshots). So the test's result is cached on its code alone, and a test that
  paints nondeterministically keeps one painting until its code changes instead of flipping on
  every run. To catch such a test, verify runs a test once more whenever it makes a painting
  that is new or changed, and CI on a pull request does the same for every painting the pull
  request changed (buck2.md, Snapshots). Where the two runs differ, or the second run fails, verify
  prints the painting with what changed and keeps going, and the pull request's summary comment
  lists it under "Flaky paintings". The first run's painting is the one accepted. Fix what the
  test reads that varies (6, Writing a test that does not flake). A painting that changes when
  nothing it shows or runs has changed is a sign of the same flake.
- Git never merges a painting. On a conflict take either side (`git checkout --theirs`) and let
  verify repaint it.
- To look at what changed: `./scripts/buck run //projects/be3:changed` writes before, after and diff
  PNGs of every painting that differs from HEAD (`-- --base REVISION`), or of those named, into
  `target/changed-paintings`.

### Documents that are not editors

`be_sdk_test::DocumentTest` paints any beui document (projects/be3/crates/beui-demo paints every demo page
this way). It is beui's `testing::Stepped` (projects/be3/guides/beui/core.md, Test and verify changes), running the real `Runner`
with drive's gestures and a frame clock, and the same `Gui` as `BeuiTest`. Its gestures go
through the drive layer, which reveals their targets; a target may also be a line of the
tree (`Target::text("Tab \"Layers\"")`), as in drive. With the clock stopped, `settle()` is
`drive settle`: it waits for input to be handled, not for animations, which move only with
`advance` or `pause`. `pause(by)` is `drive pause`: it lets `by` pass over painted frames
(a long one in bigger steps, ending a frame interval apart), as a person waiting would see it;
`advance(by)` jumps the clock without painting, and the next frame lands `by` later.

### Browser pages

A page rendered as HTML (projects/be3/crates/be-server-portal-ui's portal) is snapshotted with
`beui_paint_snapshot::BrowserSnapshot`:

    BrowserSnapshot::new([390, 844], &html)
        .file("/style.css", "text/css", css.as_bytes())
        .snapshot("sign_in_phone.browser");

The `.browser` name makes the painting a text file of the viewport, the document and every
resource it loads (beui's fonts excepted), one token per JSON line so Git diffs read well. Of the
document's `<style>`s it holds only the rules, fonts, animations and beui colours that the page uses
(browser/used.rs in beui-paint-snapshot), so a change to others leaves it as it was. Tests
compare them without a browser; projects/be3/crates/be-tool-browser-rasterizer renders them to
look at (`be-tool-local rasterize` and `changed`) in the browser tests' pinned headless Chromium,
which it starts and drives itself over the DevTools protocol on `--remote-debugging-pipe`, with
the launch switches and page settings Playwright uses. Its `:browser-rasterizer` lays Chromium
and its libraries out beside it, so it needs nothing installed. A few pages with rounded cards
draw one of two images a run, a step apart in a colour at the corners. Fix dynamic ids, form
tokens and times in fixtures.

Whatever reads a painting file (the comparison, `rasterize`, `changed`)
decodes it as beui-paint-snapshot's `Painting`, `Native` or `Browser`, whose `frames` and
`difference` cover both kinds, and draws it with beui-paint-raster's `render_painting`: a native
painting with vello_cpu, a browser one with the browser rasterizer it is given
(`BrowserSnapshot::render`). beui-paint-snapshot draws no native painting itself, since it sits
in the beui library and vello_cpu must not.

## 5. Running them

An app's tests are compiled to wasm32-wasip1, single-threaded as the app is, and run by projects/be3/crates/be-sdk-test-runner,
the same V8 runtime (be-wasm-host) be-host opens apps with, against the libraries the app ships with
(projects/be3/guides/app_libraries.md, Tests), so what they paint is what the shipped app paints
(projects/be3/decisions/app_tests_run_as_wasm_guests.md). A native build or test of an editor package
checks something that never ships. The host's own crates (be-host and its desktop crates,
beui-layer-space) paint natively with `cargo_test(snapshots = True)`. Each crate's
tests run in exactly one of these places.

    ./scripts/test //projects/be3/crates/be-app-checklist:test               # compare
    ./scripts/test //projects/be3/crates/be-app-checklist:test --update      # accept
    ./scripts/test //projects/be3/crates/be-app-checklist:test some_test     # one test

Both run on a worker and print everything the tests wrote, passing or failing; a passing run is
cached until something it reads changes (the accepted paintings only for the first, which
compares in-process). Under `./scripts/verify` a failure's output is in the
build log. Since a pass is cached, a flaky test passes again without running: reproduce a flake
with `./scripts/buck test //projects/<project>/crates/X:test -- --test-arg --nocapture` in a loop, which runs the
whole crate each time (a test that fails only beside others often fails only under load).

- A module's tests run one after another on one thread, in name order, so per-thread state
  (the frame clock, the pinned wall clock) carries from one test into the next; anything a
  harness starts afresh must be reset when it starts (`HeadlessApp::new` restarts the frame
  clock). A test that fails only after others ran passes alone: reproduce it by running the
  whole module.
- `app_tests(env = {...})` in a crate's BUCK sets rustc's environment when the test module is
  compiled, not the environment it runs in: read such a value with `option_env!`, never
  `std::env::var`, and set it from `read_config` to let `./scripts/buck test -c section.key=value`
  change it.
- A panic aborts the wasm guest. The runner then runs the tests after the one that panicked in
  another instance, and at the end lists every test that panicked with its message and call stack
  (function names, no line numbers: wasm has no Rust backtraces). Its one `test result:` line then
  says `FAILED` and how many panicked.
- A `#[should_panic]` test in a crate tested as wasm is reported as ignored and never runs, since
  a panic aborts the guest: assert on what the code returns instead (a read that fails, an
  error) rather than on a panic.
- V8 compiles the module and its libraries when the runner loads them. The runner
  opens a GPU adapter only when a test calls the gpu ABI; nothing a test compares passes
  through a GPU.

## 6. Testing editors together

An editor test fakes the host around one editor. What happens between editors (a child taking
its parent's frame, a dialog over a child pane taking the press, a tab closing its editor) lives
in the root and the app host, and is tested in projects/be3/crates/be-host-tests against be-host
itself: headless, with the dev workspace open as `:dev` has it, in a data directory of its own,
driven with `drive`'s commands (projects/be3/guides/running/drive.md), painting the whole window with every
app in it. A test fails unless the host exits cleanly at `close()`. Settled then, the root is also
made to make its layers anew, and the test fails where they differ from those it showed: something
changed that they go by without marking it (projects/be3/guides/apps/runtime.md, The layer list). It
compares the layers alone, not what the placers were told of their children nor the accessibility trees.

    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Checklist");
    host.crop("#workspace.block");
    host.record();
    host.click("#checklist.draft");
    host.type_text("buy milk");
    host.click("#checklist.add");
    host.wait("CheckBox \"buy milk\"");
    host.snapshot("a_checklist_on_a_canvas_works_in_place_and_zooms_with_it");
    host.close();

    ./scripts/test //projects/be3/crates/be-host-tests:test [NAME] [--update]

- Every step settles as `drive` does, and the clock is stopped, so carets and animations paint
  the same every run; time passes only with `pause`. A pause runs a frame only once
  the apps have answered the one before (they work on threads of their own), so an animation
  that spans a pause ends under load as it does idle. A closing dialog or alert animates out,
  so `gone` after closing one needs a `pause` past its exit first. `HostTest`'s doc comments cover cropping, and
  `Options` covers the desktop and the GPU.
- To make an app slow to answer, `host.run(&["hold", APP_ID])` (such as `be3.text`) has be-host
  hear nothing the app sends, counting it settled, until `host.run(&["hold", "off"])` hands it
  all over in order: what the host does meanwhile (giving a view the keyboard before the app
  has caught up with it, say) happens as it does when an app falls behind
  (`a_text_shown_while_its_app_is_slow_takes_the_caret_once_it_catches_up`).
- Every host test runs be-root, as be-host does natively. It paints
  without a GPU (`BEUI_RENDERER=none`): be-host tells the root it does not draw
  (`be3:root`'s `host.draws`), the root and its apps get no device and draw nothing, each app
  still presents what it painted, and each layer shows only its painting. That is all a
  snapshot compares, and lavapipe was a tenth of a test's CPU. A test that reads the window's
  pixels (`shot()`) or shows what exists only drawn (block previews and thumbnails, which are
  textures) asks for lavapipe with `Options::gpu`. `HostTest::signed_out()` starts it with no
  workspace, on its onboarding, and `HostTest::root(MODULE)` with another root guest, with no
  workspace, for what be-host owes any root: be-wasm-root-testing
  (`root_testing.wasm`), which opens windows and misbehaves as its keys ask. A snapshot paints what the root's surfaces painted (`be3:root`'s `paintings`) where its layers
  show them: its own (be-sdk-beui-root's `BeuiSurface::painting` answers for one drawn with
  beui), and the screens of the apps it embeds when the root asks them for theirs
  (`Embedded::paintings`). Every test's host stages be-root
  (apps.bzl's `BASE`); another root is staged by naming its package's label in `APPS`.
- Under `Options::desktop`, `HostTest::open_test_window(TITLE)` runs a program window in the
  desktop's compositor: be-tool-wayland-window (`WAYLAND_TEST_WINDOW` in the tests' environment),
  one window titled TITLE filled with one color at whatever size it is configured to (green once
  pressed and red once a key reached it, with `.pressed` or `.typed` added to its app id, which
  names its chip: a test waits for that before it snapshots), started
  with the variables `drive env` gives programs. Its window is still open as the host closes,
  which closes it first as its session ends (`close` answers once it has). drive's `settle` waits for a
  program window shown to draw what it was last configured to (be-host-wayland's
  `Compositor::busy`), so a painting of it is settled once its program answered. It waits for
  what draws glass too, which is made beside the frames (`Glazier`).
- Paintings are `drive paint` and fail on overflow (`drive overflows`) in the host or any app
  shown, whatever the crop.
- Each test names the apps it uses in `APPS` in projects/be3/crates/be-host-tests/BUCK (the comment there
  says how), so it builds and reruns only for those; a test missing there is refused as the
  targets are made. A block whose app is missing fails within
  seconds, naming the app. A painting that changes when only the staged apps changed means the
  test needs another editor (a row offers "Opens in" only for a type two editors edit).
- Every test runs the one `//projects/be3/crates/be-host:bin` (`BE_HOST`), with `BE_BUNDLE`, a path list as
  `PATH` is (`be_lib_build_id::bundle_directories`), naming where it finds its apps: the
  `:host-with-<apps>` directory, which holds only the apps the test names, then `:host-libraries`,
  which has every library once for all of them. Staging a host per test with its own binary and
  libraries took 800 MB each.
- Each file under src/tests/ is its own `:test-<file>` (`run_apart`), which `./scripts/test`
  picks by name; it runs its one test with `--exact`, in a be-host of its own, so the name
  `./scripts/test` adds as a filter runs nothing else.
- Use them for what only the host shows; test an editor's own behaviour in its crate. A change
  to be-host or to any app a test names reruns it (projects/be3/guides/performance.md, Keeping verify cheap).
  One to what every guest links or is linked by (its boundary, the libraries, be-wasm-link)
  rebuilds every app first, which takes over ten minutes: run it in the background.

### Shared starts

Verify, and buck2 test of `:test`, run the host tests in groups rather than one by one: the
tests that stage the same apps, `GROUP` (8) at most to a group, are one action,
`:test-shared-<apps>-<n>` (projects/be3/crates/be-host-tests/apps.bzl), which runs them one after
another. A start costs about the same whatever the test does next (V8 compiling the apps' and
libraries' modules, reading and checking them), so a group pays it once: `be_host::testing` keeps
every module it compiled, and each pure guest's check, in the group's process
(`be_wasm_host::keep_compiled`). A group of seven text tests went from 61.6 CPU s to 42.4.

- The desktop tests share a be-host process the same way: `BE3_DRIVE_SHARED=1` (the group's
  environment) makes `Driven` run each start of be-host as a session of a be-host it keeps
  between starts (projects/be3/crates/be-tool-drive/src/shared.rs), which be-host runs with
  `BE3_HOST_SESSIONS` (projects/be3/crates/be-host/src/sessions.rs): each session has its own
  data, environment, log, drive socket and thread, as a process would. A host whose session did
  not end cleanly is killed, never reused. Measured in December 2026 to see whether they could go:
  the five groups that stage the desktop, 20 tests, cost 67.5 CPU s with them and 112.6 with a
  process for each start.
- What be-host keeps per process outlives a test: keep per-host state in the host (its platform,
  `host_platform::Platform`), by its be-host (`be_host_base::shell`) or on its thread, or let go of
  it as a session starts (`forget_last_session` in sessions.rs).
- A test that passes alone but fails in its group depends on what a test before it left:
  run the group, `./scripts/test //projects/be3/crates/be-host-tests:test-shared-<apps>-<n>`, then narrow
  it down from the group's `[command]` (projects/monorepo/buck/dev/test.bzl) with fewer of its `--exact` names;
  libtest runs them in the order of their names.
- A group fails as a whole and keeps none of its paintings, and a painting that changed reruns
  the whole group (`_again` in projects/monorepo/buck/dev/test.bzl), so groups stay small.
- A test that stays costly however it is written, or of what few changes touch, is named in `THOROUGH` in
  projects/be3/crates/be-host-tests/BUCK: it runs in a group of its own, `:test-thorough-<apps>-<n>`, a
  thorough test (projects/monorepo/guides/buck2.md) that `./scripts/verify` leaves out. The name of
  each painting it makes begins with the test's own, by which verify knows not to delete it as
  unused. A change that alters one shows only under `./scripts/verify --thorough`, or
  `./scripts/test --update NAME`, which accept it.

### The test host or be-host

A host test runs on the test host, be-host's root path in process (below), unless it asks for
`Options::desktop`: the desktop, its compositor and program windows (Wayland, X11), which run in
a be-host process of their own, since other programs connect to it (what else the test host leaves
out: projects/be3/guides/test_host.md).

`Options::gpu` draws on either with lavapipe: for the window's pixels (`shot`), what a texture
holds (a kept thumbnail's, a program window's), or a lost device. A preview's texture paints
without a GPU, as the same shape, so a test of previews needs none.

A test that fails on the test host and passes on be-host has found a bug, in the program or the
test host: fix it there rather than moving the test back.

On the test host, guests step in rounds. Every instance with a step to run steps, on a thread
of its own; what each sends meanwhile waits at the round's barrier and is delivered once all
have returned, in a fixed order. The root steps between rounds, on the test's thread. The
server runs in memory on a runtime the rounds poll, and the clock is virtual: only drive
moves it (`pause`, `synced`, `clock run`). verify runs one canonical schedule, so a test does
the same every run. `stress NAME --seeds N` explores others, each seed holding some calls back
a round as a slow thread would (Debugging, below). To make a race a test of its own, hold what
it needs held:

- a call: drive's `hold GUEST METHOD CALL ROUNDS`, with `holds within-frame` first in a test
  that counts frames;
- an app: `hold APP`, which hears nothing it sends until `hold off`;
- the device's storage or clipboard: `store hold` and `pastes hold`, until `store now` and
  `pastes now` (projects/be3/guides/running/drive.md);
- the network: the test server's `slow`, `stall`, `offline` and `unreachable`
  (`HostTest::offline`, `unreachable`).

### In process, and devices of one account

A host test that asks for no desktop (`Options::desktop`) runs be-host's root path in process
(projects/be3/crates/be-host-tests/src/in_process.rs, projects/be3/guides/test_host.md): `be_host::testing`
on be-sim-host's seams, each host on a thread of its own, its instances in be-sim's rounds, drive's
commands reaching it without a socket, so it does the same every run. A command's timeout is a
count of frames, and before each command a host runs the frames it was woken for, as an event
loop does (`Stepped::frames_between_commands`); a running clock (`clock run`) moves a frame's
interval each frame. A test of what happens between devices (sync, going offline, restarting)
owns a server: `server()` makes one in memory, in a world of its own (shared rounds, the server
on the runtime they poll), and its accounts' devices join that world. While a command runs on
one device, each frame it runs is followed by a frame of every other device that wants one, as
each would run on its own.

    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    let mut phone = laptop.another_device();
    phone.offline();
    add_to_my_files(&mut laptop, "Text");
    laptop.synced();
    phone.online();
    phone.synced();
    phone.wait("TreeItem \"Text\"");

- `Server::account(name)` registers an account; a second account is a second call.
- `HostTest::device` starts be-host with the dev workspace signed in with a token the server
  issued that device, in a data directory of its own; an account's first device sets its key.
  `another_device` starts one more and pairs it, typing the code its unlock screen shows into
  the first, as a person adding a device does.
- Each device reaches the server through a link of its own (`Server::link`), which is its
  network: `offline` cuts its connections, refuses new ones and returns once the device says it
  is not connected (`drive offline`); `online` gives it back and sends `drive network`, so the
  device reconnects at once instead of when its wait for the next try runs out.
  `Server::offline` cuts every device's connections at once, without waiting for any of them to
  notice. `unreachable` takes the network away without a word, as a network that drops what it
  is sent: connections stay open and carry nothing, and the device notices only when its ping
  goes unanswered, on its frame clock, which a stopped clock's `pause` moves past a wait on the
  server (projects/be3/guides/running/drive.md, The clock). `online` ends it too. `Server::slow(by)` has the
  links made after it hold each of the server's answers a round per 16 ms of `by`.
- `restart` closes the host, failing unless it exits cleanly, and starts it on the same data. A
  device that was offline starts offline.
- `synced` is `drive synced` (projects/be3/guides/running/drive.md, Waiting): connected, nothing waiting to be
  sent, and everything it missed asked for. What another device changes arrives by push after
  that, so wait for it to show. Never pause for sync.
- Each device is a host: keep a test to two unless it needs more.
- `Player::sign_in(&server, name)` is an account with no device: a raw be-block-client peer in
  the server's world, over a link of its own (projects/be3/crates/be-host-tests/src/player.rs), as a hosted
  block's own client would be; while it waits it steps the world (each device's wanted frames,
  then a round). It opens a share link a device's dialog showed (`open_share_link`, then joining
  that organization, as a guest if need be), joins the block's session as a Join member
  (`join`), waits for the server to name a new host (`host_other_than`), and handshakes with the
  host, saying a first message on the channel it opens (`handshake`). It is how a test plays a
  hosted block from outside, as in `players_carry_on_with_the_next_host_once_the_first_closes_the_world`.

Since a test's devices run in one process, what is a whole be-host's (its notices, panics,
wakers, the desktop it runs as, its cut) is kept by the be-host a thread works for
(`be_host_base::shell::current()`), never in a plain process global. A thread a be-host spawns
works for the process's own until it `enter`s its spawner's, so capture `current()` before
spawning and enter it first thing on the thread, or what it reports lands in no device.

Debugging:

- A failure prints the steps so far as `drive` commands, which replay against
  `./scripts/buck run //projects/be3/crates/be-host:dev -- --fresh`, plus `drive tree` and the end of the
  host's log with every panic in full. A step that times out while the tree shows nothing
  pending means something asks for a frame every frame.
- A flake that shows only under load: `./scripts/buck run //projects/be3/crates/be-tool-local:bin -- stress
  NAME [--repeat N] [--parallel K] [--limit SECONDS] [--apart] [--latency MS]` builds the
  host tests once and runs the tests whose names contain NAME N times (20), K at a time (twice
  the cores). Each run is the test's own command, its `[command]` sub-target (projects/monorepo/buck/dev/test.bzl:
  projects/monorepo/crates/be-tool-run-test with the test's environment), which stops the run and everything it
  started once no test of it ended for SECONDS (300). It prints how many
  runs failed, grouped by the panic's message with the numbers blurred and the first logs of
  each group, which are under target/stress/NAME/: a failing run's output as N.log, and in
  N.logs/ the whole log of each program it drove, which each writes there as it runs, so a run
  stopped at that limit keeps them too (a failure carries only the end of one, and says
  when it logged nothing). Every run uses `:test`, the host that has every app, unless
  `--apart`: then each test runs as its own `:test-NAME`, staging only the apps it names in
  `APPS`, as verify does, which changes the timing, so try both (with several tests matched,
  N.log is N-I.log, I the test). `stress --group shared-APPS-N` (no NAME) runs a shared group
  whole instead, its tests one after another against one be-host, as verify runs it (Shared
  starts). `--latency` holds each answer the
  server sends a device of a test's `Server` (`HostTest::device`, through its link) as
  `Server::slow` does. `./scripts/test` caches a passing
  run but no failing one, so repeating it proves nothing and makes a flake look like it
  always fails. More at
  once slows every step down, but at 7 or more per core single steps pass 30 seconds with
  nothing wrong. Report a fix with its failure counts before and after, such as "3 of 200
  before, 0 of 800 after": a rate of one in a few hundred needs hundreds of runs.
  A run whose painting differs from the accepted one, as be-tool-paint-compare compares them
  for verify, fails with what changed, and keeps that variant in target/stress/NAME/N/changed/
  with a `.why` beside it (`rasterize`, then compare the pictures).
- A race between apps: `stress NAME --seeds N` runs the host tests whose names contain NAME, or
  else be-sim-host's own, once under each seed 1 to N (`BE_SIM_SEED`), each holding some calls
  back a round as a slow thread would (projects/be3/guides/test_host.md, Seeds). A failing
  seed prints the calls it held as `GUEST METHOD CALL ROUNDS`; drive's
  `hold GUEST METHOD CALL ROUNDS` lines in the test hold them again on the canonical schedule,
  which fails it again (the order within a round, which the seed also changed, is not kept). A
  test that counts frames sends `holds within-frame` first, so a held call lands in the frame
  that held it and the count holds under every seed.
- A crate's own test under load (`stress` runs host tests only): build its harness,
  `./scripts/buck build -M all //projects/<project>/crates/NAME:test-harness --show-full-output`, and run it as verify's
  part does, through `//projects/monorepo/crates/be-tool-run-test:bin` with `--one-test`, the sysroot's
  `--library-path` and `-- HARNESS --exact MODULE::TEST`, many copies at once (`xargs -P 32`),
  keeping only failing runs' output; count failures before and after as for `stress`. A test
  that panics on purpose costs a symbolized backtrace locally when `RUST_BACKTRACE` is set in
  your shell, but not on the build server, so unset it unless the backtrace is the point.
- A symptom that shows only in a log (a warning line, no failure): `./scripts/test` prints
  nothing of a passing host test, and `stress` keeps only failing runs' logs, so make the line
  panic for the moment (an `eprintln!` turned `panic!`) and run `stress NAME`: each run that
  logs it fails and keeps its logs, and the failure count is the symptom's rate. Take the panic
  out before committing; with it in place, the whole `//projects/be3/crates/be-host-tests:test` passing says
  no host test logs the line.

Writing a test that does not flake (projects/be3/decisions/host_tests_stay_flake_free.md says why these):

- Wait for what the test needs, never for time. Between devices that is `synced` and then a line
  of the tree (above). A `pause` runs frames, and runs each only
  once the apps have answered the one before it, so an animation that spans one ends the same
  under load; it is not a way to wait for a thread, a server or the network. For those use
  `wait` and `wait not` on a line of the tree, or on a node's place (`wait not ID over ID+X,Y`).
- Whatever the pointer rests on is part of the painting. A press that opens a menu or a card
  under the pointer leaves it over the new content, and whether that is highlighted depends on
  how the frames fell. A painting that is not about hover moves the pointer away first
  (`host.run(&["leave"])`); one that is about hover puts it there on purpose (`move`).
- Take a painting only of what has settled: `paint` waits until the host, the apps and the
  store have nothing left to do, and fails with what kept them busy. `HostTest::record` (so
  `snapshot`) paints twice with a settle between and fails with "the painting is not settled"
  if the two differ, whatever the test did: a hover, an animation's last step or an app's late
  frame is caught the first time it shows, on any machine. Wait for it, not for time.
- `paint` does not wait for the outbox: a painting that shows whether everything is saved (the
  host menu's first row) waits for `synced` first, or it shows "Syncing changes..." on a busy
  machine.
- `drive pause 200` before a `shot`, as drive.md says, is for a hosted Wayland or X11 program,
  which draws on its own after input; it is not a way to wait in a host test.
- Do not read the clock, the machine's speed or the order threads finish in. A test that
  passes alone and fails 1 run in 200 under `stress` is a flake whatever its author thinks.
- Run `stress` on a new host test, 100 runs at 14 at a time, before sending it. On a
  machine with fewer than 7 cores, 14 at a time is more than 2 hosts per core, and a few
  runs in a hundred then time out at the very first `wait` (the Files pane still showing
  "Loading the files" after 30 seconds, nothing wrong): they pass at `--parallel` equal to
  the cores. Count such a timeout as load, not as the test's flake, and raise nothing.
- A test fails when an app stops in it, named with why: as its host closes or restarts, or once a
  `wait` is unmet for 5 seconds. A test about stopping says so first (`HostTest::expect_stops`).
  Such a `wait` also fails at once on a block type no staged editor edits. "The app stopped
  responding" is a step that ran past `STEP_TIMEOUT`; a test whose CPU (the `run-test` line) is mostly system time was starved by its machine, which
  is load, not the test's flake.
- A hang: `gdb -p PID -batch -ex 'thread apply all bt'` on its be-host. Every thread parked with
  the window waiting on data means something changed without `host::wake()`: a lost wake, not a
  deadlock.

## 7. Testing both of beui's cores

beui has a native core and an HTML core whose primitives are DOM elements
(projects/be3/guides/beui/core.md, Cores; projects/be3/decisions/beui_has_an_html_core_on_the_web.md). projects/be3/crates/beui-tests
holds what must behave the same on both: screens (each a `#[component]` in src/lib.rs that
`Fixture` picks by name) and one `drive -` script per screen, `src/drive/NAME.drive`.

A script uses only the commands both cores answer (listed in projects/be3/crates/beui-tests/src/lib.rs).
Text metrics differ between the cores, so assert with `wait` and `wait not` on test ids or on text
the screen writes itself, never on coordinates: to check a layout, have the screen print what
it `measure`s in a `Text` (`wait 'Inner 50x20 at 140,50'`). To cross a timeout, `clock stop` and
`pause`.

- Natively, `./scripts/test //projects/be3/crates/beui-tests:test` runs each script against `:bin` with no
  GPU, once as is and once with every measurement a frame late (`--delay-measurement`), so a
  screen that relies on synchronous measurement fails.
- In a browser, `./scripts/test //projects/be3/crates/beui-tests:web-test` serves the screens built
  for `wasi_html` and runs every script in Chromium through Playwright (projects/be3/buck/program/web-test.mjs,
  `web_drive_test` in projects/be3/buck/program/drive.bzl); it is a thorough test, so `./scripts/verify
  --thorough` runs it, as `:web-test[run]`. Reading
  commands go to beui-core-html's `automate`; input is real Playwright input aimed where
  `find TARGET reveal` says, so the browser's own focus, key and IME paths run. It also runs the page's
  `checks()` (src/web/live.rs). It runs on a worker, like any test, with Node, Playwright and
  Playwright's headless Chromium pinned in projects/monorepo/buck/tools (the versions projects/be3/buck/program/browser-tests'
  lockfile names) and Chromium's libraries from `third-party/sysroot:amd64-browser`; it fails rather than
  skipping when the browser is missing. To run it by hand, set `BE3_CHROME` to a Chrome or
  Chromium and put Node's `playwright` package on `NODE_PATH`.
- A script both cores run marks a step only the browser can make with `#web COMMAND` (a comment
  natively): the browser-only commands are `activate` (clicks with no pointer events before it, as the keyboard or a screen reader does), `attribute`, `history`, `history-state` (the current
  history entry holds the page's own back entry or not), `loads` (how many times the page has
  loaded), `reload`, `selection`, `elements` (how many elements match a selector; a text's
  marks are `.beui-mark` boxes), `shot` (an element looks just as it did when that name was first
  given), `role`, `roles`, `css` (adds a stylesheet, to stand in for a
  browser without a feature: `css '* { overflow-anchor: none !important; }'` is Safari's missing
  scroll anchoring), and `share-sheet` and `shared TEXT` (a stand-in `navigator.share`, which
  Chromium on Linux lacks, and what it was handed); web-test.mjs's header says what each takes.
- To see a screen: `./scripts/buck run //projects/be3/crates/beui-tests:dev -- NAME` and `drive`; in a browser,
  serve `:web` with COOP `same-origin` and COEP `require-corp` and open
  `index.html?fixture=NAME`.
- To cover a component on both cores: add a screen to src/lib.rs, its name to `Fixture`, the
  script `src/drive/NAME.drive`, and `src/tests/NAME.rs` calling
  `drive("NAME", include_str!("../drive/NAME.drive"))`. The web test finds the script itself.
