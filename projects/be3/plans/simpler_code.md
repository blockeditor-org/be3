# Simpler code

Depends on: none at the plan level; see each step.

The user agreed to these on a survey of the code, preferring what removes the most lines or makes
a public interface simpler. Each step moves its callers in the same branch, keeps no old name,
alias or re-export, and changes no behaviour. The parts of the survey that change what the app
protocol says are steps of projects/be3/plans/a_smaller_app_protocol.md; bars are step 2 of
projects/be3/plans/a_shared_layout_tree.md, about 1,100 lines for 300 new ones, whose parts 1 and 2 (over half
of them) come now and whose parts 3 and 4 wait until apps publish their own trees.

The line counts are estimates made by reading.

## Steps

### 2. One object an app talks to

Today `EditorHost`, `EditorCore` (be-sdk), `Editor` and `Blocks` (be-sdk-beui) overlap.
`EditorHost` has 231 public functions. Of these, 3 have no caller, 11 have only tests, about 50 are called
only inside be-sdk, and 25 are queues to drain (`take_...`) beside a signal that says the same.

At the end an app has one `Editor`. What it may ask is a method, what it may read is a `Live<T>` (the
value now, and a callback when it changes), and what happens is a callback, not a queue. The whole
interface, what becomes of each function of today and the steps to build it are in
projects/be3/plans/one_editor.md.

1,000 to 1,500 lines.

### 7. be-host-stack: one way from a call to the store

A call from the core or an editor goes through a public function (177 of them, many only wrapping a
command), one of about 75 `Command`s, and the worker's match that unpacks it and calls a function of the same name.

At the end the caller holds the stack, and a call is one function that runs in the worker, beside what it
changes. What must be answered later returns a future rather than taking a reply. What the reader sees
at once stays apart from what the worker keeps, as now.

1,000 to 1,500 lines; nothing changes for an app. Depends on: the storage steps of
projects/be3/plans/freezing_block_types.md, which rewrite the same files.

### 8. be-host-stack: one way to run

The app runs the stack only as a guest. `native.rs` runs it on a thread of its own, with a lock and a
`Condvar` that a guest never waits on, for the tests alone. About 60 lines ask which it is.

At the end the worker runs on its caller's executor everywhere, natively too, and nothing in the crate blocks.
A test drives it until what it waits for is there.

1,000 to 2,000 lines, but some 400 test files lean on the waits. Depends on: step 7.
