# The real root is its own crate, not the testing root

The root be-host runs is a guest crate of its own, `projects/be3/crates/be-root`,
not the testing root (be-sdk-root-testing) grown in place. What was first built
in the testing root to prove each area of `be3:root` moves into the real root
rather than being copied.

The testing root itself is being retired
(projects/be3/plans/host_as_platform_adapter.md, step 34): it kept copies of
areas be-root has (toasts, a dialog, the lock screen, the statistics panel) and
changed together with be-root in most commits that changed it. be-root is tested
directly, and the host's contract with any root on the minimal root,
be-wasm-root-testing.

## Why

- The testing root is shaped for tests, not people: an F-key for each dialog
  (F2 to F12), one dialog surface of a fixed 152 points that several dialogs
  overflow, a triangle app at a fixed origin, and fixtures such as
  `UNLOCKS_TWICE` that hand over a stray password on purpose. None belongs in
  the product.
- The real root was worded and laid out as be-host's own UI was (`src/ui`,
  since deleted), so the switch to it changed nothing a person sees; the
  testing root's paintings are its own and need not follow be-host's.
- Each keeps one job: a change to the product does not repaint the fixture's
  paintings, and a test of the platform does not wait on the product's UI.

## Rejected

- **Growing the testing root into the real root in place:** less moving, but
  its test-only keys, sizes and fixtures would ship, or be fenced off behind
  flags that are two roots in one crate.
- **Copying those areas into a new crate and keeping them in the testing
  root too:** two copies of each area to keep in step, which is what moving
  them avoids.
