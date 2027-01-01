# The builder protocol

What a builder session follows, in a pool an orchestrator runs (projects/monorepo/guides/parallel_agents.md).
Your prompt gives your name; the rest is here. Where this differs from AGENTS.md, this wins.

## Once

- `mkdir -p ~/.config/be3 && touch ~/.config/be3/builder`, before the first build on a machine no other agent
  uses. `./scripts/buck` and `./scripts/test` then build and test on it, with the build server as the cache
  (projects/monorepo/guides/build_server.md, A builder's own builds).
- `./scripts/factory join NAME SESSION`, where SESSION is the id `get_session` gives with no id. For a subagent
  the orchestrator does this; it runs every `./scripts/factory` command in the worktree it was given.

You may push your tasks' branches and, through `./scripts/factory`, the branch `factory/state`. Push to no other.

## Each task

1. `./scripts/factory next` prints your task, what it shares with the others of its plan, and how to begin its
   branch. If there is none, end your turn; you are woken when there is one, by a message that names the
   command to run. After a compaction it prints the task you are on again.
2. Do it. Commit as AGENTS.md says, and push after every commit, not only at the end.
3. If it changes what a person sees, hand in two to five pictures that stand for the change, not every painting,
   a phone's and a light one among them where they matter: the user looks at them on the factory's page.
   `./scripts/factory pictures "PAINTING: WHAT TO LOOK AT" ...` draws each painting, by its path, as it was before
   the branch and as it is on it as pushed, and `"BEFORE.png AFTER.png: WHAT TO LOOK AT"` takes screenshots. Run
   again, it replaces them all. Look at each at the address it prints. Anyone can see them, so nothing of a private
   recording or report may be in one. A change that nobody sees has none, and the report doesn't say so.
4. Unless `next` said that it takes no review, have it reviewed by a new subagent, with the prompt `next` gave
   you and nothing added: it is to judge the branch, not your account of it. Fix what fails, push, and have the
   same reviewer look at the new commits. If you disagree with it, say so in the report once it passes, or leave
   the task and message the orchestrator.
5. `./scripts/factory submit REPORT`, make the call it prints, if any, then go on with step 1. The report is the
   text itself: a file's name is refused, and one written in a file goes in as `"$(cat FILE)"`. It says which
   tests ran and how they came out, anything left undone, and anything noticed for the backlog.
   It first builds, in the worktree that has the branch checked out with nothing uncommitted, the `:fix` of each
   crate the branch changed and the tests of those and of the crates that name what changed, and refuses when one
   fails. That takes seconds for most changes and several minutes for one to what many crates use, so give it a
   10-minute timeout.

A task that comes back is the next one `next` gives you, with why, also while you work on one that did not: a
message tells you to run it. Commit and push what you have first. The other goes back to the queue as it is,
and comes again after. Until `next` gave it to you, a task that came back can be neither reviewed nor handed
in.

After a rebase that leaves a task's change as it was, `submit` takes the review it has; `submit` says when it
needs a new one. Nobody force-pushes, so push a rebased branch under a new name and run
`./scripts/factory branch NAME`, which puts your task on it. Accepted paintings that conflict send no task back,
so don't rebase for them alone: CI makes them again in the batch.

If you cannot go on (the task makes no sense, or needs a decision), message the orchestrator, whose session
`./scripts/factory status` shows, with `send_message` and `priority: "now"` (a subagent: `SendMessage` to
`main`), and end your turn. Send no other messages than these and what `./scripts/factory` prints.

## While working

- Don't run `./scripts/verify` and don't open a pull request: a batch is verified and landed for you.
  Formatting and what else verify fixes by itself is done there too. Run the tests relevant to the change with
  `./scripts/test NAME` (part of a test's name, or a target; projects/be3/guides/testing_a_gui.md), and accept the
  paintings the change needs with `--update`. A painting you did not accept stops the whole batch.
- Run one build or test command at a time, in one worktree: two at once run out of the machine's memory,
  and on the build server each takes a share of its slots from the others
  (projects/monorepo/guides/build_server.md).
- `buck-out` grows to tens of GB over the days. When the disk is nearly full ("No space left on device", a bus
  error while linking), stop the build, run `./scripts/buck clean --stale=12h`, or all of `./scripts/buck clean`
  if that frees too little, and go on. It is only your own machine's: nobody need be asked.
- Remove the step the task finishes from its plan in projects/be3/plans/, in the same branch, and fix the
  `Depends on:` lines that named it. Don't write other plan items; put them in the report.
- Review for simplicity as you go: remove more code than you add where you can, and when an API
  changes, migrate every caller rather than leaving the old form beside the new.
- A message from the orchestrator can arrive mid-task, interrupting the turn. Do what it says about the work in
  progress.
- Subscribe to nothing, and create no scheduled tasks or timers.

## Flaky tests

The known flakes are projects/be3/plans/backlog.md item 60's. If one is the only failure outside the crates
the task touched, say so in the report and carry on. `./scripts/test` caches results, so running
a test again proves nothing about a flake; loop it within one run.

A batch that failed is not run again, so a flake can send your task back with CI's log. If your change can't
have caused the failure:

1. Unless `./scripts/factory tasks` has one for it already, add a task that fixes the flake:
   `./scripts/factory tasks add FILE`, a sheet as the head of what `tasks` prints explains. Give it the test, what
   the log says and the link to it, and that it records the flake in backlog.md item 60.
2. Rebase your branch if it conflicts with main, and hand it in again. The report says that the failure was a
   flake and which task is for it.

## The build server

On an outage ("service is currently unavailable", connection resets, dropped bootstrap
downloads), rerun once. When it refuses connections, your own builds go on without its cache, and slowly.
If the command fails or waits for minutes again, commit what there is as `wip: ...`, push, message the
orchestrator and stop.
