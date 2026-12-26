# Reproducible recordings

A development build in which recording was turned on keeps what its guests were given, across
starts, until it is turned off. When the person sees a fault they mark it with one tap, go on, and
write what was wrong then or later. Later they save all their reports as one file and send it, and
an agent replays each on a Linux VM, step by step, as often as it likes. A deployed build holds none
of this.

It is one implementation for every native platform: nothing in Java, over JNI or chosen by the
platform. The web has none of it.

Paths are from projects/be3/crates unless they begin with `projects/`.

## What reaches a guest

Every native guest is a `be_wasm_host::App`, stepped one way (be-wasm-host/src/lib.rs:836-1073). A
step depends on the guest's memory, its inbox and what its imports answer, and nothing else, so
**each guest replays alone**. The order between guests matters only for showing them side by side,
which each step's time gives.

| What | Where | In a recording |
| --- | --- | --- |
| Frames, from the spawner or a sibling | `App::deliver`, lib.rs:956 | recorded as bytes |
| Answers of sockets, fetches, timers, siblings | come as frames too: `Capable`, be-wasm-host/src/capabilities.rs:110, 211 | recorded with the frames |
| Which export ran (`start`, `step`, `shutdown`), and why | `App::call`, lib.rs:922; be-wasm-guest-host/src/thread.rs:252, 552 | recorded; a wake is only another step |
| Clocks and random numbers | be-wasm-host/src/wasi.rs:1006-1052 | the answers recorded |
| Files | granted to the stack alone (be-sdk-root/src/stack.rs:198) | not recorded, below |
| GPU: about 250 imports, and `tickets.poll` for what ends later | `bind!`, be-wasm-host/src/gpu.rs:197-274, through `answered`:128; `poll`, be-wasm-gpu-host/src/webgpu/objects.rs:2931 | every answer recorded (handles, limits, mapped bytes, errors, settled tickets); no draw is made again |
| Lists the host returns | written through the guest's `cabi_realloc`, be-wasm-host/src/owing.rs:119-149 | each size asked and the bytes written, so a replay calls it alike |
| `memory.grow` | V8, up to `MEMORY_LIMIT` (lib.rs:79) | nothing: the same module grows alike |
| A step stopped for taking too long | `INTERRUPTED`, lib.rs:926-934; the root's from step 2 | an unfinished step, where the replay stops: a hang replays into the hang |

**arm64 against x86-64.** V8 follows wasm, which leaves open only the bits of a NaN and relaxed
SIMD. A scan of all 60-odd modules in an APK found no relaxed SIMD. NaNs are not made canonical
(projects/be3/decisions/guests_run_on_v8.md:51), though what guests encode is
(be-wasm-schema/src/lib.rs:57). A guest that branches on a NaN's sign could still diverge. The check
below says so if one ever does.

**Divergence is always noticed.** Each step also keeps a hash of the imports called, their scalar
arguments and the frames sent. A replay compares it, and stops at the first step that differs.

## The log, and compacting it

Measured on a headless debug host on x86-64 at phone size (412x915 at 2.6), not on a phone:

- The log is small: typing gave the root 580 frames of 50 KB in about 15 s and the text 55 KB;
  swiping gave the root 790 frames of 175 KB and the text 8 KB. By their number, clock reads and GPU
  answers add a few KB. At 120 Hz expect a few tens of KB a second while a finger moves, and nothing
  idle. Large pastes and pictures are the exception.
- Memories are large: root 32 MB, workspace and file tree 20 each, a text 20 to 42. zstd takes those
  of all guests from 77-122 MB to 20-26 MB.

So a guest's log runs **from its start** for as long as it is short, and a snapshot is taken only
when it has grown: one every half minute would cost more than the log it replaces. An app let go of
after 30 s idle (`IDLE_TIMEOUT`, be-sdk-root/src/children.rs:967) begins a new log when it is
started again.

**The log is on the disk, not in memory.** Each step's record goes to a buffer. A low-priority
thread compresses the buffers and appends them to the guest's file once a second, so a recording
holds under 1 MB of memory, and a killed process loses at most a second. A file is ended at each
mark and never changed after. A report names the files it needs, and one goes once neither a live
log nor a report names it. (No hard links: Android refuses them to apps.)

**A snapshot is the linear memory.** The scan found that nothing else changes after linking: no
module has `table.set`, `table.grow`, `table.init`, `memory.init` or a passive segment, and the only
global set after start is the stack pointer, which is back where it began between two steps. So
modules are built as they are: read the memory's backing store (`Memory::Fixed`,
be-wasm-host/src/state.rs:48) between steps, and restore by linking the same modules
(be-wasm-host/src/dylink.rs:62-126), growing the memory and writing it. The host's side (open
operations, resources, GPU objects) is not saved, since every answer it will give is in the log
after.

- A guest is due a snapshot when its log passes 8 MB compressed (these limits are first guesses). It
  is taken between two steps, on the guest's own thread (the frame's thread for the root, which is
  stepped inline, be-wasm-root-host/src/native.rs:151-174), once no input came for 2 s and no frame
  is due.
- A step that arrives while it is copied goes first, and the copy begins again at the next quiet
  moment. A guest never quiet has it done anyway at 16 MB, in one late frame, which the log notes.
- The files from the snapshot before last and older then go, so a guest keeps one to two spans. All
  guests together keep 256 MB: past it the longest-stopped guests' files go first.

Rejected: fork (not with V8's threads); tracking written pages with the kernel (each platform its
own way, and it clashes with V8's trap handler); saving only changed pages (comparing costs what the
copy does); restarting guests (it loses what the person is doing).

## What is recorded, and what never is

Recorded: the root, the workspace and every other app that holds neither files nor the network. Not
recorded: the stack, which holds the account's keys, tokens and files; an app granted the network
(boat, be-app-boat/manifest.json:36, and map), whose answers may hold credentials the host cannot
tell from data; workers and type modules, whose answers the recorded guests hold as frames. The
recorder reads this from the grants an instance is given, so no list of names needs keeping.

**Secrets are kept out by their type.** Every secret on a protocol is a `Password`
(be-wasm-password/src/lib.rs:13; its uses: be-wasm-stack-api/src/lib.rs:121, 768-778, 1116-1189;
be-wasm-root-api/src/lib.rs:500-566, 662).

- Encoding a `Password` sets a `secret` bit in the head of the frame that carries it.
- So does the frame that says a view shows a masked field, a new part of its window requests sent as
  the field appears, before it can be typed in.
- A guest that **receives** a frame with the bit, or sends one for a masked field, is not recorded
  from that step on. What came before is kept and still replays.
- A guest that **sends** a `Password` with no such warning before it (a link pasted in an ordinary
  field) has its whole recording deleted, and that of the run's earlier marks: the secret came in as
  plain input before.
- Either way it is recorded again only once started afresh, as its memory may still hold the secret:
  for the root, at the app's next start. This is rare: a recovery phrase, an invitation or contact
  link, a Wi-Fi password.

What stays in: the text, names and pictures of what is open, contacts' names and emails, what was
pasted and whatever a terminal showed, a password typed there or in ordinary text included. The list
says this in one sentence, with the time it reaches back to, above its Save button.

**A deployed build has none of it.** The recorder is one new crate, be-host-recorder. be-wasm-host
has only an `Option<Arc<dyn Recorder>>` that nothing else implements. be-host is built a second time
with a feature that depends on the crate, for `:native`, `:dev`, `:android` and `:android-dist` (the
be3-ci build the person installs). `:android-release`, `:native-dist`, the web's, and a new
`:native-release` use the plain one; the deploy takes `:native-release` where it takes `:native`
today (be-tool-local/BUCK:60). Two checks hold it: a graph check in `./scripts/verify` that nothing
deployed depends on the crate, and the deploy refusing a binary that holds the crate's marker
string.

## The strip, the list, and marking

**The strip** is the top 20 points of the host's main window, below its safe area, while recording
is on, on every platform; in a login session it is on the first display. Tapping it marks. It says
that it records, or what it does not, how many reports there are, and "Marked 14:32" for a moment.
Its end, "Reports", opens the list over the whole window. **Ctrl+Shift+F12** marks too, in any of
be-host's windows.

**One small guest draws both**, be-reports, a root module of its own over beui (be-sdk-beui-root).
The host already runs a second root for Space, and that code is used again:
`be_host_root::start_over` (be-host-root/src/lib.rs:156) starts a root that can spawn nothing,
`be_host_space::Space` (be-host-space/src/lib.rs:213, 300-340) runs it on a thread of its own, hands
it input and takes its frames, and `RootShell::frame_over` (be-host/src/root/space.rs:550) shows
them. The general part of that thread moves out of be-host-space, which keeps what is Space's.
be-reports is never recorded, so what is typed in it is not either, and it works when be-root does
not. While recording is on it costs a V8 isolate, a thread and about 20 MB (what the smallest beui
apps hold), and no CPU while it shows nothing new.

Rejected: a panel in be-root (what is typed there is in the root's recording, and it goes when the
root does); beui natively in be-host-recorder (the least code, but no UI is to be built in the host
again: projects/be3/plans/host_as_platform_adapter.md, 31a, and `COMPONENT_USERS`,
projects/be3/buck/layers.bzl:145).

**The root is unaware.** `RootShell::update` (be-host/src/root.rs:2125) hands `frame` an area less
the strip and the top safe area. The root's size and safe area (root.rs:1469-1483), its tree (1589),
its input method's area (1859), its layers, and the first display and where its points start
(root/window.rs:512-540) all follow that area. `RootShell::input` (root.rs:2288) hears all input
before the root does: what begins in the strip goes to be-reports until it is let go, the rest moves
up by the strip, and the key's press and release stay with the host. While the list is open all
input is be-reports', and the root hears its pointers cancelled and its focus gone, as from a window
that lost it.

**When something is stuck.** An app that is stuck does not hold the root's frame past its deadline,
so the strip answers. A slow or stuck root does: it is stepped on the frame's thread, and nothing in
the window answers until its step ends. Today nothing ends a root's step that never does:
`STEP_TIMEOUT` is only looked at between its steps (be-wasm-root-host/src/lib.rs:1440-1455), and
only apps on threads have an `Interrupter` (be-wasm-host/src/lib.rs:237). So the root gets one too,
in every build: a watching thread interrupts a step after `STEP_TIMEOUT` (10 s), and that marks
itself.

A tap that waited still marks, with the time it carries (`Taken::Input`): when the finger touched on
Android and in a login session, and when it was read under winit, which gives no other
(beui-platform-winit/src/lib.rs:376). For that the host has to outlive its root, where today it
closes the window as the root stops (root.rs:1001, 2258). While recording is on, be-reports then
fills the window, says the root stopped and shows the list, and the host exits as the person closes
it.

**A mark** keeps the time, the step each guest is in, the performance report (be-host/src/report.rs)
and a picture. The recorder's thread ends the current files, which the report names, so no recording
is copied. A step under way is included as far as it got. The report reaches back over all that is
kept, at least a minute unless the guest started later. A guest that stops by a fault (panic, trap,
out of memory, interrupted) marks itself, once per module a run. A run that ended neither closed nor
in the background, where a system may end it, is offered as a report at the next start.

**The picture** is the renderer's read-back of what it last showed, on every platform: the recorder
is a runner `Layer` that asks for a capture (`wants_capture`, `captured`,
beui-runner/src/layer.rs:98-102; beui-renderer-wgpu/src/present.rs:453). One frame after the mark
waits for the copy and may be late. There is none while a guest is private.

**The switch**, "Record for bug reports", is in be-root's Performance panel, with a "Reports" button
that opens the list. They are three calls of `be3:root` (`recording`, `record`, `show-reports`),
refused by a host without the recorder, so the panel does not offer them. The switch takes effect at
the next start, which the panel offers, since a log begins with its guest. Turning it off removes
the strip and the logs and keeps the reports. The host keeps it beside the reports, not in an
account.

**The list** shows each report's picture and time, with a text field that may stay empty and a
button to delete it, over an interface of its own served as `compositor` is
(be-wasm-root-host/src/lib.rs:1625). Reports stay under `reports/` in the host's data directory
until deleted. Each holds its text and picture, the performance report, the build's id, each
module's SHA-256, the device and the recordings.

**Save** makes one `reports.zip` of the chosen reports (all, to begin with), opens the save-file
dialog there already is (be-host-base/src/host.rs:524), and then offers to delete them. The person
sends the file as they like. A login session has no such dialog (beui-platform-drm does not
implement be-lib-window-system/src/platform.rs:179): there, as wherever saving fails, the zip stays
in `reports/` and the list shows its path. The zip is at most 25 MB: past it recordings go, oldest
report first, and the list and the zip say which. Text and pictures always fit.

## Replaying

    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip [REPORT] [GUEST]

lists the reports, then the guests of one, then replays one: each step with its time, its frames
decoded to method names and sizes, its imports and how long it took. `--to TIME` stops there. Going
back means replaying again.

- **The same modules, by hash.** The build helper keeps every build it made, APKs and native, by
  commit (`manifest_url`, be-tool-build-helper-protocol/src/lib.rs:155), so nothing new needs
  keeping. The report's build id is git's hash of the tree, which finds the commit. For another
  build, `--build PATH`, an APK or a folder: a pull request's APK is an artifact for 7 days
  (.github/workflows/ci.yml:333). A module with another hash is refused.
- **Seeing it without a GPU.** Paintings come from display lists, not pixels. At the stop the tool
  sends the guest one more call, `paintings`, which every app and the root answer
  (be-sdk-api/src/lib.rs:5256; be-wasm-root-api/src/lib.rs:1213), and writes it as a `.paint` and a
  PNG. The tree is in the frames the guest sent (`frame-done.accessibility`). Going on replays from
  the log again, so what that call changed does not matter.
- **With changed code.** A log from a guest's start can be fed to a rebuilt module; one that begins
  at a snapshot cannot, since addresses move. Logging to stderr changes no recorded import, so the
  whole log stays true. Any other change is true up to the first step that differs, where the replay
  stops and says how.
- **As a test.** `--test DIR` writes the frames given to the guest, to that step, as a fixture for
  be-sim-host (projects/be3/guides/test_host.md). It starts a hand-written test: recordings are not
  checked in, as they hold private text and go stale with the protocols.

A replay cannot reach faults in the host, the renderer, the platform, the stack or the server: of
those a report has only the picture and the performance report.

## Cost

Unknown on a phone until step 4. The budget: 0.1 ms of CPU a frame at 120 Hz over all threads, 1 MB
of memory, 100 MB written in an hour of use, and nothing at all while idle. The performance report
gains a line with each, and be-tool-bench runs `app-gestures` with the recorder on and off. The
recorder drops to marks alone, and says so, when its thread falls 4 MB behind.

## Steps

In order, by one builder; each leans on those before.

### 1. A recording replays, in a test
be-wasm-host, be-host-recorder (new). The `Recorder` hook at the places the table names, the format,
and the replayer as a library. It settles the greatest doubt, that something reaches a guest unseen.
Done when: tests record the root and an app through typing, scrolling, a resize, a GPU error and an
app's interrupted step, and each step's hash matches in a replay in a fresh process with no GPU; a
changed answer is reported at its step; a test reading every shipped module fails on relaxed SIMD, a
table changed after start or a global set other than the stack pointer.

### 2. The strip, marks and the list, without recordings
be-reports (new), be-host-space, be-host-root, be-host, be-host-recorder, be-wasm-root-api,
be-wasm-root-host, be-root, be-tool-local. All of "The strip, the list, and marking" but recordings,
and both checks on deployed builds: the person can use it from here. A mark also times copying,
hashing and compressing the root's memory into its report (x86-64: 32 MB copied in 5-13 ms, zstd
60-95), so the first zip from a phone says whether step 6 fits it, and whether the chat takes the
file.
Done when: host tests mark by tap and by key, also with an app held in a step; a root in an endless
loop is interrupted and marks itself, and a tap that waited marks with its own time; a text is
written later and read from the saved zip; no input the root had holds a tap on the strip, the key
or that text; the root paints as in a window that much shorter; paintings show the strip, the list
empty and filled, and a stopped root's.

### 3. Frames that carry secrets say so
be-wasm-password, be-wasm-schema, be-wasm-ops, be-sdk-api, be-sdk-beui, be-sdk-root, beui-core. The
`secret` bit, and the masked field's.
Done when: tests see the bit on every method that carries a `Password`, on a masked field appearing
in an app and in the root, and on none of an ordinary session's frames, a start with a signed-in
account among them.

### 4. Recording
be-host-recorder, be-host, be-tool-bench. Logs on disk from each guest's start; what is recorded and
what is not; runs that ended badly; the list's sentence. Until step 6 a guest whose log passes 32 MB
is recorded no more until it starts again.
Done when: host tests type a sentinel in every masked field, paste one as a contact link and show
one as a recovery phrase, and no file of the recorder holds it once decompressed; a killed host's
run is offered at the next start, and one ended in the background is not; the bench shows the cost
with it on and off.

### 5. The replay tool
be-tool-replay (new), be-tool-build-helper-protocol. "Replaying" for one guest, but for `--test`,
and projects/be3/guides/running/replay.md. Open: whether an app answers `paintings` in the step that
asks or only with its next frame, which the tool would then send too.
Done when: a report made by a host test replays from its zip alone, its painting equals the one the
live host made at the mark, and a module rebuilt with a logging line replays to the end.

### 6. Snapshots
be-wasm-host, be-host-recorder. If a phone's copy of the root proves over 30 ms in all, first leave
out the pages still equal to the module's own data.
Done when: a test with a limit of a few KB takes snapshots under typing and scrolling, each replays
with matching hashes, no frame waits on a copy, the disk stays in its bound, and the secrets' test
passes with snapshots.

### 7. The whole window
be-tool-replay, beui-root-painting. Replays the root and every recorded guest to one time, puts
their paintings together as the window's (`compose`), a child not recorded shown as an empty box
with its name, and serves `drive`'s `tree`, `paint` and `find` over it, read only.
Done when: the composed painting of a recorded host test equals the live window's, less the strip.

### 8. From a recording to a test
be-tool-replay, be-sim-host. `--test`, and its place in projects/be3/guides/testing_a_gui.md.
Done when: a fault planted in an app is recorded, exported as a fixture and fails there, and passes
with the fault gone.

Later, once a report wanted one: workers and type modules, which the same recorder can take.
