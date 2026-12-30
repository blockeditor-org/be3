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
- Rename and the picker open in a dialog their placer draws, a sheet on a phone, rather than drawing their own sheet and
  hearing Escape themselves.

### 7. be-host-stack: one way from a call to the store

A call from the core or an editor goes through a public function (182 of them, 81 of which send a command),
one of 67 `Command`s, some ten functions that sort commands by a list of their names, and the worker's match,
which unpacks it and calls a function of the same name.

At the end what is asked and answered is one function that says what the worker must know of it and holds what
runs there, and it returns a future. What only changes something (`Operate`, `Create`, `Edit`, `Attach`) stays a
`Command`: the worker holds it back, puts it back and lets it wait by looking into it. What the reader sees at
once stays apart from what the worker keeps, as now.

Four landings in this order, each by itself, about 1,400 lines without tests and locks. What goes was counted
in be-host-stack on Dec 29; what is put in was tried for landing 2, drafted uncompiled for landing 3 and
estimated for the others. No frozen format changes.
Depends on: the storage steps of projects/be3/plans/freezing_block_types.md.

1. **Commands and answers stay in memory.** About 240 lines go, and the 629 of the crate's `schema.lock`.
   - Goes: a command is encoded and decoded on its way to the worker, and its answer on the way back, though
     both sides share one memory everywhere. So `CommandPost`, `Commands`, `Command::encode` and `decode`,
     `Ahead` and `Members` (which carry an `Instant` and an `OrdSet` as bytes), the numbers of `Reply` with
     `Stack::waiting`, and the `Schema` of all 45 types that derive it, none of them frozen. Then the `Schema` of
     types of other crates that only a command carried (`Unsendable` and `OpenedNotification`, by reading).
   - Stays: a channel of `Command`. A `Reply` holds what it calls back, and `Told` carries it, with its answer, to
     where the `Seen` is taken.
   - Tests first: an answer is heard only once the `Seen` with what its command did can be read; one dropped
     unanswered, or waiting as the stack stops, calls back nothing; with no stack it is refused at once
     (`a_reply_travels_as_its_number_and_one_dropped_unanswered_drops_what_waits` has the last two, over bytes).
   - Check again once the freeze has landed: each of the 45 types is unfrozen, and none is kept on disk or sent
     between two builds, the recorder's reports included.
   - Meets none of what b/lost-access-5 and b/damaged-bytes-4-wip change.

2. **A lock is taken by one word.** 440 lines go (325 put in, 765 removed, by a trial over the crate).
   - Goes: `.lock().unwrap_or_else(PoisonError::into_inner)`, 325 times in 19 files, on lines of its own in most.
   - Stays: one method of the crate's own that does the same. The other crates write it about 250 times; the
     same script can take them after.
   - Tests first: none, since no behaviour can change.
   - Meets every open branch that touches the crate, since it is everywhere: made by a script on the tip it
     lands on, when the fewest are open. Of b/damaged-bytes-4-wip and b/lost-access-5 it meets worker.rs
     (`drain_outbox`, the arm of `RestoreUnsent`). No landing touches peer.rs, which is where most of theirs is.

3. **A call to the server is one function.** About 620 lines go (1,240 now, 620 after, 100 of them what
   carries a call), and by estimate 40 in be-host-blocks and be-host-core.
   - Goes: 18 of the `Command`s and the six enums within them (opening a push stays one until landing 4),
     `refuse_offline`, `served`, `needs_connection` and `asks_server_of`, their names in the other lists,
     `serve_command`, `members`, `share_link`, `invitations`, `contact` and `change_block_agent`, the functions
     that wrap them with a callback, and the channels that make a future of a callback again. `ban` goes too:
     only a test calls it, which can call `Peer::ban`.
   - Stays: `call(Ask { .. }, async move |at| ..)` in a module of its own, run in the lane (`Served`). `Ask` says
     the call's name, its block, whether it changes who holds the keys, what a person asked for, and what it is
     refused with offline.
   - Changes, as one way needs: contacts, share links, invitations and making agents leave the loop for the lane,
     so a silent server no longer holds up edits behind them (by reading; the test below shows it by failing before). Mutes and push endpoints, now beside
     both, wait their turn in the lane. A server lost midway is told in the words of a refusal offline for every
     call, not only for sharing, leaving and pairing.
   - Tests first: calls reach the server in the order they were made, though their answers are awaited in
     another or never (so a call is sent as it is made, not as its future is first polled); a share link asked of
     a silent server holds up no edit (as `a_version_command_waiting_on_a_silent_server_holds_up_no_edit`); one made
     while the device attaches waits for that; each is refused offline in its own words; a move waits
     behind a call that changes keys; one unanswered as the stack stops is told as not done.
   - Meets none of what those two branches change. Depends on: landing 1.

4. **A read is one function too.** About 140 lines go, by estimate: draft it first, and leave it out under 100.
   - Goes: `Export`, `PlainFile`, `FileOfContent`, `ReadStored`, `OfStoredFile`, `StoreDropped`, `Revision`,
     `Thumbnail` and the opening of a push, with `Asked` and `Answered`, `ThumbnailAsk` and `ThumbnailAnswer`, whose
     every caller unpacks the one answer it can get.
   - Stays: the same `call`, with a word in `Ask` for one that runs in the loop with the replicas, as `LoopCall`s
     do. The push runs beside both, so a silent server never holds up a notification.
   - Tests first: a read asked after an edit answers with the edit; restoring an older version waits until the
     server ordered what was edited (`seals_first`); a thumbnail is written while the lane is held up.
   - Meets none of what those two branches change. Depends on: landing 3.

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
