# The real root is its own crate, and a test's root draws no UI

The root be-host runs is a guest crate of its own, `projects/be3/crates/be-root`, tested as the
product. What a host owes any root is tested on be-wasm-root-testing, the minimal root: it knows
nothing of be3, draws no UI, and grows only what a check of the host needs. A `be3:root` feature
lands in be-root with its test, never in a fixture first.

## Why

- A root shaped for tests has an F-key for each thing it does and misbehaves on purpose (it hands
  over a stray password, or describes a tree that is not one). None of it belongs in the product.
- A fixture that shows UI repeats the product's. A third root, be-sdk-root-testing, embedded an
  app and drew toasts, a dialog, the lock screen and the statistics panel, all of which be-root
  has. It changed with be-root in most commits that changed it, so every change to `be3:root` was
  made in three roots. It was deleted.

## Rejected

- **Growing the testing root into the real root in place:** less moving, but
  its test-only keys, sizes and fixtures would ship, or be fenced off behind
  flags that are two roots in one crate.
- **Keeping a testing root built on be-sdk-root and beui beside be-root:** two copies of each area
  to keep in step.
