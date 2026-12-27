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
guest's log is on the disk from its start, and what is secret beyond the workspace (the account's
sign-in and keys, other workspaces' secrets) is in none; what is in the workspace may be. The order between guests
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

Built for one guest (projects/be3/guides/running/replay.md; be-tool-replay). Left:

- **From a snapshot** no changed module can be played, since addresses move: `--module` then refuses.
- **As a test.** `--test DIR` writes the frames given to the guest, to that step, as a fixture for
  be-sim-host (projects/be3/guides/test_host.md). It starts a hand-written test: recordings are not
  checked in, as they hold private text and go stale with the protocols.

## Cost

The budget: 0.1 ms of CPU a frame at 120 Hz over all threads, 1 MB of memory, 100 MB written in an
hour of use, and nothing at all while idle. The performance report's `recorder:` line and
be-tool-bench's `app-recorder` say what it is. Measured on a Linux VM with steps 1 to 5, optimised, in
six passes of nonstop gestures: 4 to 10 µs a step on the recorder's thread, 151 to 152 MB an hour, at
most 2.1 MB waiting (4.2 MB in one pass), and in a minute left alone one more wakeup for about each
frame drawn. The disk and the memory are over the budget; the `recorder:` line of a phone in ordinary
use decides whether they need work.

## Steps

In order, by one builder; each leans on those before.

### 6. Snapshots
be-wasm-host, be-host-recorder. If a phone's copy of the root proves over 30 ms in all, first leave
out the pages still equal to the module's own data.
Done when: a test with a limit of a few KB takes snapshots under typing and scrolling, each replays
with matching hashes, no frame waits on a copy, the disk stays in its bound, and no snapshot holds
the account's password, phrase or keys: a guest that is hidden is not copied.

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
