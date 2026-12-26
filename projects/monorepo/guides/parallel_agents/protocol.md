# The builder protocol

What a builder session follows, in a pool a coordinator runs (projects/monorepo/guides/parallel_agents.md). The
coordinator's message names its own session id, the integration branch, and the task with its
branch; the rest is here. Where this differs from AGENTS.md, this wins.

## The machine

Once, before the first build on a machine no other agent uses: `mkdir -p ~/.config/be3 && touch
~/.config/be3/builder`. `./scripts/buck` and `./scripts/test` then build and test on it, with the build
server as the cache (projects/monorepo/guides/build_server.md, A builder's own builds). A subagent on the
coordinator's machine doesn't.

## Each task

- `git fetch origin INTEGRATION`, and make the task's branch from its tip.
- Commit as AGENTS.md says, and push after every commit (`git push -u origin BRANCH`), not only
  at the end.
- Don't run `./scripts/verify` and don't open a pull request: the coordinator verifies and lands.
  Apply formatting, run the tests relevant to the change with `./scripts/test NAME` (host tests
  are filtered the same way; projects/be3/guides/testing_a_gui.md), and accept the paintings the change needs
  with `--update`.
- Run one build or test command at a time, in one worktree: two at once run out of the machine's memory,
  and on the build server each takes a share of its slots from the others
  (projects/monorepo/guides/build_server.md).
- Remove the step the task finishes from its plan in projects/be3/plans/, in the same branch, and fix the
  `Depends on:` lines that named it. Don't write other plan items; put them in the report.
- Review for simplicity as you go: remove more code than you add where you can, and when an API
  changes, migrate every caller rather than leaving the old form beside the new.
- Don't watch pull requests, subscribe to anything, or create scheduled tasks or timers.

## The report

- Send it with `send_message` to the coordinator's session (load the tool first: `ToolSearch`
  with `select:mcp__claude-code-remote__send_message`), and repeat it as the final reply.
- Send it only when the task is finished or blocked, never as a progress note.
- It says: the branch, its commits, which tests ran and how they came out, anything left undone,
  and anything noticed for the backlog.
- A message from the coordinator can arrive mid-task, interrupting the turn. Do what it says
  about the work in progress (finish the current step first, unless it says to switch), and
  answer it in the next report, not with a report of its own.
- The coordinator's answer carries review fixes or the next task. A branch stays the builder's
  until it lands: fixes and rebases onto the integration branch come back to it.

## Flaky tests

The known flakes are projects/be3/plans/backlog.md item 60's. If one is the only failure outside the crates
the task touched, say so in the report and carry on. `./scripts/test` caches results, so running
a test again proves nothing about a flake; loop it within one run.

## The build server

On an outage ("service is currently unavailable", connection resets, dropped bootstrap
downloads), rerun once. When it refuses connections, your own builds go on without its cache, and slowly.
If the command fails or waits for minutes again, commit what there is as `wip: ...`, push, report and
stop.
