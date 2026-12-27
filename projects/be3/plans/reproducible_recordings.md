# Reproducible recordings

A development build in which recording was turned on keeps what its guests were given, across
starts, until it is turned off. When the person sees a fault they mark it with one tap, go on, and
write what was wrong then or later. Later they save all their reports as one file and send it, and
an agent replays each on a Linux VM, step by step, as often as it likes. A deployed build holds none
of this.

It is one implementation for every native platform: nothing in Java, over JNI or chosen by the
platform. The web has none of it.

Paths are from projects/be3/crates unless they begin with `projects/`.

## Replaying

Built for a guest and for the whole window (projects/be3/guides/running/replay.md; be-tool-replay). Left:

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

### 8. From a recording to a test
be-tool-replay, be-sim-host. `--test`, and its place in projects/be3/guides/testing_a_gui.md.
Done when: a fault planted in an app is recorded, exported as a fixture and fails there, and passes
with the fault gone.

Later, once a report wanted one: workers and type modules, which the same recorder can take.
