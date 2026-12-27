# Reproducible recordings

A development build in which recording was turned on keeps what its guests were given, across
starts, until it is turned off. When the person sees a fault they mark it with one tap, go on, and
write what was wrong then or later. Later they save all their reports as one file and send it, and
an agent replays each on a Linux VM, step by step, as often as it likes. A deployed build holds none
of this.

It is one implementation for every native platform: nothing in Java, over JNI or chosen by the
platform. The web has none of it.

Paths are from projects/be3/crates unless they begin with `projects/`.

## Recording

Built (projects/be3/guides/apps/runtime.md, Recording a guest and Reports; be-host-recorder): each
guest's log is on the disk from its start, and what is secret is in none. The order between guests
matters only for showing them side by side, which each step's time gives.

The log is small and memories are large, measured on a headless debug host on x86-64 at phone size
(412x915 at 2.6), not on a phone: typing gave the root 580 frames of 50 KB in about 15 s, swiping 790
of 175 KB; the root's memory is 32 MB, workspace's and file tree's 20 each, a text's 20 to 42, and
zstd takes those of all guests from 77-122 MB to 20-26 MB. So a guest's log runs from its start for as
long as it is short, and a snapshot is taken only when it has grown: one every half minute would cost
more than the log it replaces.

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
- The files from the snapshot before last and older then go, so a guest keeps one to two spans, and
  the 32 MB past which a guest is recorded no more go.

Rejected: fork (not with V8's threads); tracking written pages with the kernel (each platform its
own way, and it clashes with V8's trap handler); saving only changed pages (comparing costs what the
copy does); restarting guests (it loses what the person is doing).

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

The budget: 0.1 ms of CPU a frame at 120 Hz over all threads, 1 MB of memory, 100 MB written in an
hour of use, and nothing at all while idle. The performance report's `recorder:` line and
be-tool-bench's `app-recorder` say what it is.

## Steps

In order, by one builder; each leans on those before.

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
