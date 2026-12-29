# Simpler code

Depends on: none at the plan level; see each step.

The user agreed to these on a survey of the code, preferring what removes the most lines or makes
a public interface simpler. Each step moves its callers in the same branch, keeps no old name,
alias or re-export, and changes no behaviour. The parts of the survey that change what the app
protocol says are steps of projects/be3/plans/a_smaller_app_protocol.md; bars are step 2 of
projects/be3/plans/a_shared_layout_tree.md, which waits until apps publish their own trees.

The line counts are estimates made by reading.

## Steps

### 3. One form for a dialog, and one way to close it

A dialog is a `Dialog`. `DialogBody` alone is only for what is shown in a frame another document draws, and
`DialogFrame` only for such a frame. Each says one `on_dismiss`, once, which its close button, Cancel, Escape, back and
the scrim all reach, and only `open` going false closes it; nothing in a dialog handles Escape itself.
Unlike the other steps this one changes what a person sees, where it says so. What is left:

- be-sdk-shell's artifact settings and Export dialogs, the same around another child, become one, and so do the
  bodies of New Game and of a block made from a file, which repeat Cancel, Create and its wait. About 75 lines.
- Starting a sandbox in the boat and a game's controls (Resign) ask in an alert over the page, which a person sees, not in their row. About 30 lines.
- The picker's card (`PickerCard`) leaves hearing Escape and back to `AppDialog`, as the rename form does.

A sheet stays with whoever draws what scrolls in it, so Rename and the picker keep drawing their own.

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
