# A recording goes on from a copy of its guest's whole memory

A recorded guest's log grows from its start. Past 8 MB on the disk its linear memory is copied, once
it rested for 2 s, and the log goes on from there (projects/be3/guides/apps/runtime.md, Recording a
guest). The guest's own thread makes the copy, as a step ends that it is woken for, on every platform
alike. Nothing but the memory changes after linking, so a guest linked again with the copy goes on
as it was.

Rejected:

- **A copy every half minute**, whatever the log: a guest's memory is 20 to 42 MB, which costs more
  than the log it replaces.
- **A copy on the recorder's thread, beside the guest**: the guest waits for nothing, but a memory may
  be read from another thread only where V8's trap handler keeps it in place, which it never does on
  Android, so phones made no copy and lost their longest recordings at 32 MB. It took atomic reads of
  the whole memory and a second way for guests that never rest. A copy on the guest's thread takes
  2 ms for 20 to 30 MB on a Linux VM and 9 to 13 ms the first time, when its pages are new (42 MB: 6
  and 19 ms), some minutes apart, at a moment nothing moves.
- **Fork**: V8's threads do not survive it.
- **Tracking written pages with the kernel**: each platform has its own way, and it clashes with V8's
  trap handler.
- **Saving only the pages that changed**: comparing costs what copying does.
- **Starting the guest again**: it loses what the person is doing.

Left out:

- **Writing what an app was given as a fixture for a test** (`be-tool-replay --test`): it cannot take
  the root, nor a recording that begins with a copy, which a long one does, and nobody has needed it.
  A replay shows the steps that matter, and a test is written by hand from them.

The budget it was made for is 0.1 ms of CPU a frame at 120 Hz over all threads, 1 MB of memory,
100 MB written in an hour of use, and nothing while idle. Measured with optimised builds on a Linux VM:

- 150 flings of 120 scrolls in a large text took 317 and 315 ms of CPU each with recording (two
  passes, means) and 333 and 318 ms without; the recorder's thread took 0.5 ms of it, 4 µs a scroll.
- `app-recorder`, whose passes are too short for a copy, wrote 149 to 152 MB an hour of nonstop
  gestures, with at most 2.1 MB waiting (4.2 MB in two of six passes).
- 1100 of the flings without a pause, eight and a half minutes, wrote 363 MB an hour with the copies
  (one run). A guest that never rested was copied in a step, once seen: the step waited 9.6 ms for
  it, and the recorder's thread took 87 ms of CPU in that fling.

The disk is over its budget under such use, which is faster than a person's. The `recorder:` line of a
phone in ordinary use decides whether the disk and that step need work.
