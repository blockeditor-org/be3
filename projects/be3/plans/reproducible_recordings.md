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

A guest's recording replays alone, in another process with no GPU, each step checked against what it
did (projects/be3/guides/apps/runtime.md, Recording a guest; be-host-recorder). So far it is kept in
memory and only tests ask for one. The order between guests matters only for showing them side by
side, which each step's time gives.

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

**A snapshot is the linear memory.** Nothing else changes after linking, which a test holds every
staged module to: the table is not touched, `memory.init` and the globals but the stack pointer are
used only by the functions the linker makes, which linking again runs again, and the stack pointer is
back where it began between two steps. So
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

## Marks and reports

The strip, the list, the marks and saving are built (projects/be3/guides/apps/runtime.md, Reports).
What recordings add to them:

- The strip says what is not recorded, if anything is not.
- A mark keeps the step each guest is in. The recorder's thread ends the current files, which the
  report names, so no recording is copied. A step under way is included as far as it got. The report
  reaches back over all that is kept, at least a minute unless the guest started later.
- A run that ended neither closed nor in the background, where a system may end it, is offered as a
  report at the next start.
- There is no picture while a guest is private.
- Turning recording off removes the logs.
- Past 25 MB recordings leave the zip, oldest report first, before pictures do, and the list and the
  zip say which.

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
