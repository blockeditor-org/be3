# Running parallel agents

How an orchestrating agent has many others work at once. `./scripts/factory`
(projects/monorepo/crates/be-tool-factory) does what needs no judgement: the queue, who works on what,
batches, landing, finding what broke a batch, and waking whoever has something to do. A user's prompt may
set different numbers or rules for a run; where it does, it wins over this guide.

## Roles

- **Orchestrator**: one session. It turns what the user asks for into tasks, orders them, decides what
  `factory` asks it, and starts and replaces builders. It writes no code itself.
- **Builders**: cloud sessions, each on its own VM, or where that won't do, subagents of the orchestrator's
  (below). A builder does one task at a time, has it reviewed, hands it in and takes the next
  (projects/monorepo/guides/parallel_agents/protocol.md).
- **Reviewers**: a new subagent of the builder's for each task, prompted with nothing but
  projects/monorepo/guides/parallel_agents/reviewer.md and the task's number.

## How it fits together

- **The state** is `state.json` on the branch `factory/state`, a commit for each change, so
  `git log origin/factory/state` is the history. Everyone writes it, only through `factory`; a push that is not
  on its tip is refused and the change made again. The repository is public, and so are the tasks, reviews and
  reports in it: what the user wants kept private stays out of them.
- **Waking an agent** that ended its turn, however long ago, takes a message from another agent: a command
  prints the call, of `send_message` or `SendMessage`, for whoever waits and now has something to do, and its
  caller makes it. So is a builder woken whose task came back while it works on another: it takes up that one
  first.
- **The inbox** is a draft pull request (`factory/inbox/orchestrator`) the orchestrator subscribes to, where CI
  says that it is done with a batch. Only a bot's comment, as CI's is, wakes a session: one an agent writes is
  posted as the user, whose own comments are not delivered. Anyone can comment on a public repository, so
  nothing there is followed but `Run: ./scripts/factory run`.
- **No command waits** for anybody, and each says what its caller does next: run another command, send a
  message, or end the turn. Only `submit` takes longer than a moment: it builds what CI would fail on first.
- **A batch** is a pull request (`factory/batch/N`) of every ready task, up to 8, cherry-picked onto main. CI
  verifies it and pushes autofixes, as on any pull request, and its last job wakes the orchestrator.
- **To watch it**, people open https://nl.be3.pfg.pw/factory with the dashboard's token
  (projects/monorepo/guides/build_server.md, The dashboard). `projects/monorepo/servers/build/factory` is its code; it reads the state's
  history, so a change to what `state.json` holds may need one there. It draws which tasks wait for which, by plan, and
  shows the pictures builders hand in, which are in the storage zone be-previews.
- `factory` is built from the checkout it runs in. A checkout whose `factory` is of another version than the
  state is refused: run it from main's tip.

## The orchestrator

Join once, as `get_session` with no id names your session, then subscribe to the pull request it names:

```
./scripts/factory join orchestrator SESSION
```

- **Tasks** are edited as one sheet, any number at once: `./scripts/factory tasks > FILE`, edit it, then
  `./scripts/factory tasks apply FILE`. Moving a task reorders it, deleting it drops it, and fields hold it
  (`hold:`), order it (`after:`) or give it to a builder (`builder:`), who takes it before those anyone may; the
  sheet's head explains them. Only what the edit changed is applied, so what happened meanwhile stays.
  `./scripts/factory tasks add FILE` adds a sheet of new tasks alone. A new one with `ready: WHY` lands its
  `branch:` as it is, and no builder is woken for it. One with `review: no` is handed in without a review, and
  CI verifies it as any other: give it to what the user says isn't important, and to every task of projects/cvl
  and projects/citygame. Where one of theirs also changes what other projects build with, leave it out, and say
  in the task that only that part is reviewed. A task under way whose text changed prints the message to send
  its builder.
- Every task stands alone, with what its plan's tasks share: the work, the files, what is known or ruled out and
  the decisions already made. A builder has nothing else. Settle open design questions first, or make the question the task.
- **A plan goes on the board whole.** When one lands, every step of it becomes a task at once, with `after:` for
  what it depends on, in its plan or another. A last one, after them all, compares the whole with the design if the plan
  has one. A step nobody has thought through yet is a task too, whose work is to write the tasks for it. Its builder
  puts them on the board before handing it in, with `tasks apply`, and into the `after:` of whatever waited for it,
  which is handed out too early otherwise. They all say `plan: NAME`, and the sheet's `=== plan: NAME` holds what they share:
  the plan's file, a link to its design, decisions that hold for all. `next` and `show` print that with each task,
  so its builder and its reviewer read it. A plan goes with its last task.
- A task that makes a design or a plan says in its text who approves it: you, unless the user asked to. Approve it yourself as you read its
  report, turn its steps into tasks at once, and show the user the result without waiting for an answer.
- Record the user's standing decisions in `projects/*/decisions/`, not in tasks or your own notes.
- **`./scripts/factory run`** whenever it says to, a comment wakes you, or you marked something ready. It lands
  the batch if CI passed it, sends back what conflicts or breaks, and makes the next batch. It prints the
  reports of what landed, which no later command does: put what they say for the backlog there, or in a task.
- **Decisions.** `run` stops at a batch in which CI accepted snapshots no branch did; those that conflicted are
  their task's change. Look at them with the command it prints, then `approve`, or `return ID WHY`
  the task that caused them. Ask the user only what you cannot decide.
- `return ID WHY` also takes back a task whose review you disagree with, and `ready ID` lands one whatever its
  review said. Your word is over the reviewer's.
- **A failed batch** is never run again as it was. One of several tasks is split until the task that broke it
  fails alone, and a task that fails alone goes back to its builder with the log. The search ends, and the
  others go on with everything that is ready, once one of them that was sent back is handed in with its change
  mended. When the log already shows whose fault it is, `return` that task instead of waiting for the search.
- `./scripts/factory status` is everything there is to know after a restart or a compaction. It marks a task
  `STUCK` whose branch got no push for 3 hours: read the builder's latest `result` (`list_events` with
  `kinds: ["result"]`), then message or replace it. It marks a builder `NO TASK` who is awake with nothing
  to do, as when the message a command printed for it was never sent: send it.
- When the user reverses a decision that already landed, the task is a `git revert` of it alone.

### Builders

- Start one with `create_session`: `source_url` (the repository), `source_revision` (`main`) and a prompt
  that gives its name and points it at projects/monorepo/guides/parallel_agents/protocol.md. Omit
  `permission_mode`: the child inherits yours, and a more permissive one is refused.
- Keep what the protocol says in that file, not in prompts or tasks.
- A subagent of yours is a builder like any other where the work needs this machine, as with a private
  recording, or every other builder has urgent work. Make it a worktree, and start it there with a prompt that
  gives its name, the worktree and the protocol, and has it end its turn. Then run, in that worktree,
  `./scripts/factory join NAME AGENT`, where AGENT is the id it was started with, and send it
  `Run: ./scripts/factory next` with `SendMessage`. Only your session reaches it, so a builder who wakes it sends
  you the call to make.
- A builder that idles over an hour has lost its prompt cache, and waking it reads its whole context uncached.
  Replace one that has compacted more than once, or whose next tasks are in an unrelated part of the code: archive
  its session, `./scripts/factory leave NAME`, and start another. Only what it pushed survives.
- Send a message only when `factory` prints one, or to a stuck builder, with `send_message` and
  `priority: "now"`: any other waits for the turn to end, which may be hours.
- If a running task must stop at once, `interrupt_session` its builder, then drop or change the task.
- When the usage limit is reached every session stops; message each to resume after it resets.

## Landing

- Land only through `factory`. main's history is linear, and it is deployed twice a day
  (projects/be3/guides/hosting.md, Deploying), so it is fit to deploy at every push. A push to main by hand is
  verified only with the next batch or deployment, and the batch under way is made and verified again.
- One verify runs at a time. CI verifies (the `ci` job of .github/workflows/ci.yml) a batch's pull request, and
  a new batch's run cancels what still runs for the one before it. A push to main is not verified again: what a
  batch lands is the commit that passed. There only the
  Android and Firefox jobs run, which batches leave out. Nothing runs for a task's branch or the inbox. Two
  verifies can still run beside a batch's: that of a pull request from outside the factory, at each push to it,
  and the Deploy workflow's, of main's head before it is deployed.
- CI publishes a bootstrap on pull requests alone, and batches are pull requests, so a change to
  projects/monorepo/crates/be-tool-bootstrap lands as any other (projects/monorepo/guides/bootstrap.md).
- Conflicts in what `./scripts/buckify` writes are settled by running it, and in the accepted snapshots of a
  package by CI making them again: until then the batch has what was there first, and one that either side
  deleted stays deleted. Any other goes back to the task's builder.
- The APK of what landed is an artifact of main's CI run, which `run` links; the same run starts it in the
  emulator. It is not built for a batch.
- CI's builds come behind everyone else's on the build server (projects/monorepo/guides/build_server.md, Builds
  share the worker), so a `./scripts/verify` run beside a batch delays it. Nobody here needs one.
- After an outage of the build server a batch fails like any other. If its log shows that
  (projects/monorepo/guides/build_server.md, When a build keeps failing), ask the user how to continue rather
  than let the search blame a task.

## Flaky tests

- Every flake gets fixed, as a task of its own, which also records it in projects/be3/plans/backlog.md item 60. No
  batch is run again to find out. A builder whose task failed alone on something it can't have caused adds the task
  (projects/monorepo/guides/parallel_agents/protocol.md, Flaky tests). When `run` says that a batch of several
  failed, look at its log: if it shows a flake, add the task yourself. The search goes on meanwhile, and lands
  the batch's tasks in smaller ones.
- `./scripts/test` caches results, so running a test again proves nothing about a flake; loop it within one run,
  and say how the flake was counted.
