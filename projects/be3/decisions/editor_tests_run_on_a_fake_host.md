# Editor tests run on a fake host, not on the test host

An editor's tests run it alone, in be-sdk-test's `BeuiTest`, against a fake of the host and its
block stack (`ContentStore`), rather than on the test host (projects/be3/guides/test_host.md) with
be-root, the stack's instance, the type modules and be-server in memory.

## Why

- The test host costs at least 3.6 times as much a test. CPU seconds per test, December 2026:

  | Editor | `BeuiTest` | Test host, in the workspace | Test host, the editor alone |
  | --- | --- | --- | --- |
  | example-counter | 0.28 | 2.6 | 1.0 |
  | infinite-canvas | 0.29 | 3.0 | 1.1 |
  | presentation, with children | 0.17 | 4.6 | not measured |

  The last column is the least it could cost: no workspace around the editor, and only as far as
  the editor open and empty. Each process adds 1 to 1.5 seconds of start-up. For the apps' 935 or
  so tests even that least is some 600 to 700 more CPU seconds in every verify, where they take
  about 300.
- At least 382 of those tests reach inside the app or the store (its signals, what it wrote, an
  edit held back, a refusal), which nothing outside the process running the app can.
- The fake is no second copy of the hard part: `ContentStore` runs the real replica
  (be-sdk-type-guest, in process) and the real dispatcher (be-sdk-app-host), and stands in only for
  the calls the replica and the dispatcher make of their host. Read against be-block-type-host and
  be-host-blocks, that layer differed in six places, each now fixed: three could hide a bug in an
  app (a reader's edits landed, a viewer's commands and writes did, and an app could write in the
  log of another app's block).
- What guards that layer from drifting is judging access in the code both run, never in each: the
  replica drops what an editor attached read-only sends, and the dispatcher refuses a call the
  account's access does not allow (`may` in be-sdk-app-host's blocks.rs) by what its store says of
  the block.

## What would change it

The test host starting and stepping several times faster, so that an editor alone on it costs
about what `BeuiTest` does.

## Rejected

- Both harnesses, with some editor tests moved over: two ways to write one test. What needs the
  real host is a host test (projects/be3/guides/testing_a_gui.md).
- Checks run against both `ContentStore` and the block stack, to keep the two in step: every
  difference found was in the thin layer above, where sharing the code that judges access leaves
  less to differ than a second set of tests would find.
