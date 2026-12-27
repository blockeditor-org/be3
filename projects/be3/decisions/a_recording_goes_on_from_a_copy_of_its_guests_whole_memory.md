# A recording goes on from a copy of its guest's whole memory

A recorded guest's log grows from its start. Past 8 MB on the disk its linear memory is copied, once
it rested for 2 s, and the log goes on from there (projects/be3/guides/apps/runtime.md, Recording a
guest). Nothing but the memory changes after linking, so a guest linked again with the copy goes on
as it was.

Rejected:

- **A copy every half minute**, whatever the log: a guest's memory is 20 to 42 MB, which costs more
  than the log it replaces.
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
100 MB written in an hour of use, and nothing while idle. Before copies, an optimised build on a Linux
VM took 4 to 10 µs a step on the recorder's thread, but wrote 151 to 152 MB an hour of nonstop
gestures, with at most 2.1 MB waiting (4.2 MB in one of six passes). The `recorder:` line of a phone
in ordinary use decides whether the disk and the memory need work.
