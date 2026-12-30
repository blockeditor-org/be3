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
What is left:

- The picker's card (`PickerCard`) leaves hearing Escape and back to `AppDialog`, as the rename form does.

A sheet stays with whoever draws what scrolls in it, so Rename and the picker keep drawing their own.

### 7. be-host-stack: one way from a call to the store

A read from the core or an editor goes through a public function, one of the `Command`s, some ten functions
that sort commands by a list of their names, and the worker's match, which unpacks it and calls a function of
the same name. A call to the server is one function already (be-host-stack/src/calls.rs).

At the end every read is too: a function that says what the worker must know of it and holds what runs there,
and returns a future. What only changes something (`Operate`, `Create`, `Edit`, `Attach`) stays a
`Command`: the worker holds it back, puts it back and lets it wait by looking into it. What the reader sees at
once stays apart from what the worker keeps, as now.

Two landings, each by itself, about 580 lines without tests and locks. What goes was counted in be-host-stack
on Dec 29; what is put in was tried for landing 1 and estimated for landing 2. No frozen format changes.
Depends on: the storage steps of projects/be3/plans/freezing_block_types.md.

1. **A lock is taken by one word.** 440 lines go (325 put in, 765 removed, by a trial over the crate).
   - Goes: `.lock().unwrap_or_else(PoisonError::into_inner)`, 325 times in 19 files, on lines of its own in most.
   - Stays: one method of the crate's own that does the same. The other crates write it about 250 times; the
     same script can take them after.
   - Tests first: none, since no behaviour can change.
   - Meets every open branch that touches the crate, since it is everywhere: made by a script on the tip it
     lands on, when the fewest are open. Of b/damaged-bytes-4-wip and b/lost-access-5 it meets worker.rs
     (`drain_outbox`, the arm of `RestoreUnsent`). No landing touches peer.rs, which is where most of theirs is.

2. **A read is one function too.** About 140 lines go, by estimate: draft it first, and leave it out under 100.
   - Goes: `Export`, `PlainFile`, `FileOfContent`, `ReadStored`, `OfStoredFile`, `StoreDropped`, `Revision`,
     `Thumbnail` and the opening of a push, with `Asked` and `Answered`, `ThumbnailAsk` and `ThumbnailAnswer`, whose
     every caller unpacks the one answer it can get.
   - Stays: the same `call`, with a word in `Ask` for one that runs in the loop with the replicas, as `LoopCall`s
     do. The push runs beside both, so a silent server never holds up a notification.
   - Tests first: a read asked after an edit answers with the edit; restoring an older version waits until the
     server ordered what was edited (`seals_first`); a thumbnail is written while the lane is held up.
   - Meets none of what those two branches change.

Left out, as they don't pay:

- The commands that only change something as functions: the worker looks into them to hold them back
  (`Wanted::defer`), to put them back (`put_back`) and to lay them over what the reader sees, so each would still
  need its fields told beside its function.
- A caller that holds the stack in place of the crate's one: some 180 functions would take it, their callers and
  tests would pass it, and nothing goes. Step 8 may need it; it is judged there.
- Futures for a child's change, an undo and a flush (`ChildChanged`, `History`, `Flush`): a move asks each frame
  whether its step was made, and holds several at once.

### 8. be-host-stack: one way to run

The app runs the stack only as a guest. `native.rs` runs it on a thread of its own, with a lock and a
`Condvar` that a guest never waits on, for the tests alone. About 60 lines ask which it is.

At the end the worker runs on its caller's executor everywhere, natively too, and nothing in the crate blocks.
A test drives it until what it waits for is there.

1,000 to 2,000 lines, but some 400 test files lean on the waits. Depends on: step 7.
