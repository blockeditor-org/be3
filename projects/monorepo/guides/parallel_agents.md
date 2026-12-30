# Running parallel subagents

How a coordinating agent splits a large task across subagents. A user's prompt may set
different numbers or rules for a run; where it does, it wins over this guide.

## Roles

- **Coordinator**: one session. It picks the work, writes the task messages, sends branches
  to review, runs `./scripts/verify` and lands work on the integration branch. It builds
  nothing else itself.
- **Builders**: a pool of cloud sessions, 3 by default, each on its own VM, so they don't
  compete for memory, disk, the buck2 daemon or the headless be-host. A builder does one task
  at a time and gets its next task when it reports the last one.
- **Reviewers**: subagents on the coordinator's VM (the Agent tool), one per branch. They read
  code and run no builds, so they don't count against the builder limit.

Subagents that do build on the coordinator's VM each need a worktree, whose buck2 daemon and
relay hold 2 to 3 GB until `./scripts/buck kill`: run no more than two beside a verify. Worktrees
share one stash, so none of them uses `git stash`.

Builders build on their own machines, so the build server limits only how many verifies and
coordinators' builds run at once. Never make `~/.config/be3/builder` on the coordinator's VM: its
agents share four cores.

## The integration branch

- It is `main`, once the user has asked for work to be pushed there; otherwise work goes in pull
  requests. Its history is linear. Main is deployed twice
  a day (projects/be3/guides/hosting.md, Deploying), so leave it fit to deploy at every push.
- A push gets no autofixes and publishes no bootstrap, which CI does on pull requests alone: a
  change to projects/monorepo/crates/be-tool-bootstrap lands through one of its own
  (projects/monorepo/guides/bootstrap.md).
- Only the coordinator moves and pushes it, and only with work that passed review and a
  `./scripts/verify`. There is no merge queue, so it also merges the pull requests the user names:
  their commits rebased onto main's tip, verified there, then pushed as they were verified.
- The coordinator keeps its running state in a file in its scratchpad: the pool's session
  ids, each one's task and branch, the queue, branches in review, and changes of plan waiting
  for a builder to finish. It reads that file rather than old transcripts.

## Builders

- Start one with `create_session`: `source_url` (the repository), `source_revision` (the
  integration branch) and `outcome_branch` (its first task's branch). Without
  `outcome_branch` the session's system prompt assigns it a generated `claude/...` branch and
  forbids pushing anywhere else. Omit `permission_mode`: the child inherits the
  coordinator's, and a more permissive one is refused.
- The first message points the builder at projects/monorepo/guides/parallel_agents/protocol.md, which it
  follows, and gives the coordinator's session id (`get_session` with no id), the integration
  branch, and the task with its branch. Keep what the protocol says in that file, not in task
  messages. A child can't read the coordinator's scratchpad.
- Every task message stands alone: the task, the files, what is known or ruled out and the
  decisions already made. A builder's earlier context helps but can't be relied on: after an
  automatic compaction only a summary of it is left.
- A builder owns its branch until it lands: review fixes and rebases over conflicts go back
  to the builder that wrote it, even if it has started its next task.
- Give a builder its next task in the message that answers its report (the review fixes, or
  "landed; next: ..."), so it is never woken only to wait.
- A builder that idles over an hour has lost its prompt cache, and waking it re-reads its
  whole context uncached. When there is no work for it, archive it rather than park it.
  Replace a builder (archive it, start a fresh one) once it has compacted more than once, or
  when its next task is in an unrelated part of the code.
- A builder that starts a long command in the background ends its turn to wait, so
  `list_sessions` shows it `IDLE`. It is still working (its `status_bucket` stays `WORKING`)
  and wakes when the command exits. Tell if it is done by its report, its bucket
  (`COMPLETED`) or its latest `result` (`list_events` with `kinds: ["result"]`). If a report
  never arrives, read that rather than waiting.

## Changing course

A builder's turn lasts its whole task, and a message sent with `priority: "next"` or
`"later"` (or none) waits for that turn to end, so it arrives after the builder has reported
and moved on, crossing its report. So:

- Send every message to a builder with `send_message` and `priority: "now"`. It interrupts the
  turn at its next checkpoint, and the builder reads it and carries on with the message folded
  in; nothing it did is lost.
- Say in the message what the builder should do with work in progress: finish the current
  step first, or switch now. Review fixes for an earlier branch say which branch they go on.
- Settle open design questions before handing out a task, or make the question the task.
  Most changes of course come from a vague task message.
- If a running task must stop (it builds on a decision just reversed, or duplicates another
  task), call `interrupt_session`, archive the session, and start a fresh builder on its
  branch, saying what the old one was doing. Only what it pushed survives: archiving drops its
  VM.

## Review

- Every branch is reviewed before it lands, docs included. A reviewer gets the branch, the
  task it was given and the integration tip, fetches the branch into its own worktree and
  reads `git diff <tip>...<branch>`. It returns its verdict as its result: must-fix items,
  and suggestions that don't block landing.
- It reviews for correctness and for simplicity: could the same change be cleaner or more
  general; does it leave the code conceptually simpler; could concepts be unified. A changed
  API has all its callers migrated, with no old forms left beside the new, however much churn
  that takes.
- It looks for options nobody needs: a setting, switch, flag, mode or prop where picking one
  behaviour would do. The coordinator has them removed, even ones a plan names. An option that
  matters can be added later, once something justifies it.
- Must-fix items go back to the branch's builder, and the fixed branch to the same reviewer
  for a review of the new commits only. Suggestions that don't block go into
  `projects/be3/plans/backlog.md`.

## Landing

- Land in batches. The coordinator cherry-picks every reviewed branch onto the integration
  tip in its own worktree, and runs one `./scripts/verify` over them all, in the background
  with a two-hour timeout: beside busy builders it can run for over an hour, with little output.
  Only one verify runs at a time.
- If it passes, commit verify's autofixes and push. Check `git status` first: verify accepts
  paintings and regenerates files, so a pass that left changes isn't clean until they are
  committed.
- If it fails, find which branches the failures belong to (their crates, or verify again
  without them), land the rest and send those back to their builders.
- After a `Cargo.toml` dependency change, the first verify regenerates the crates' facts and
  `Cargo.lock` and fails; rerun it.
- If a branch conflicts when cherry-picked, its builder rebases it onto the tip and pushes it
  again, and it joins the next batch.
- Move commits with rebase or cherry-pick. `git reset --soft` onto a moved integration branch
  commits the old tree over it and silently reverts others' work. Check that
  `git diff <tip before> HEAD` touches only the batch's files.
- The permission classifier may refuse a builder's force push after a rebase; take its
  commits from its report and cherry-pick them.
- When the user reverses a decision that already landed, `git revert` it separately, so the
  change and its revert can be dropped together when tidying history.

## Flaky tests

- Every flake gets fixed. A batch may land with a failure that is a known or newly found
  flake, but the fix goes into `projects/be3/plans/backlog.md` and the queue at once.
- Keep every known flake in projects/be3/plans/backlog.md item 60, which the protocol points builders at:
  one that is the only failure outside a builder's crates is reported and passed over.
  Otherwise every builder stalls on it.
- `./scripts/test` caches results, so running a test again proves nothing about a flake; loop
  it within one run, and say how the flake was counted.

## The build server

- It shares its slots out by buck2 command (projects/monorepo/guides/build_server.md, Builds share the worker),
  and a verify gets one share like any other. Keep verifies few, by landing every waiting branch in one.
- On an outage a builder goes on without the cache or stops, as the protocol says.
- The coordinator reruns a failed verify once; if that fails too, it stops starting work and
  asks the user how to continue.
- When the usage limit is reached every session stops; message each to resume after it
  resets.

## The coordinator's VM

The coordinator's verify worktree and the reviewers' worktrees share one VM.

- Make each from the integration tip (`git -C /home/user/be3 worktree add /home/user/wt/<name>
  <branch>`); the Agent tool's `isolation: "worktree"` has produced stale bases.
- Memory: the VM has 15G and a worktree's buck2 daemon takes about 1.5G. Run
  `./scripts/buck kill` in a worktree once its verify is done.
- Disk: a `buck-out` can reach 11G; delete it after `./scripts/buck kill` (the build server
  caches everything).
- `pkill -x buck2` or `pkill -x be-host` kills every worktree's process, not only the caller's.
