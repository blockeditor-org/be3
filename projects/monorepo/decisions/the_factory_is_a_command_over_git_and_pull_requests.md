# The factory is a command over a git branch and pull requests

`./scripts/factory` (projects/monorepo/guides/parallel_agents.md) keeps the queue of many agents' work in a file on
the branch `factory/state`, has CI verify a batch at a time, and prints the message that wakes an agent, for its caller
to send. CI runs the same command to land what it verified and make the next batch (.github/workflows/factory.yml), and
may push to main (the user's decision, 1 January 2027). It wakes the orchestrating agent with a comment on a pull request that
agent is subscribed to, only for what needs a decision or a message. There is no service.

## Why

- **The orchestrator was the queue.** Every hand-in, review and landing passed through one agent's context as
  messages, which arrived late, crossed, and were summarized away. Once nothing reached main for 10 hours.
- **A pull request's subscription outlives the container.** A command that waits, or a monitor, is killed within 30
  minutes or with the container, and has to be started again by waking the agent. A comment or a message wakes it only when there
  is something to do.
- **CI verifies** because the work is the build server's either way (its verify job is under two minutes when all is
  cached), it goes on while the orchestrator sleeps, it already pushes autofixes and shows changed paintings, and the
  branches' code then does not run where main is pushed from.
- **CI lands** because landing needs no judgement: waiting for an agent to wake and run one command left batches that had
  passed lying there, and read that agent's whole context each time. Its token lies only within reach of main's code: the
  workflow and the command are main's, and a batch's code runs only in the job that verifies it.
- **A command starts CI itself**, with a `repository_dispatch`, which takes the right to push that every agent here has, and runs main's
  workflow. What it prints for its caller to do is sometimes not done.
- **One verify for a batch**: verifying each branch, and again as it merges, costs the build server several times as
  much.
- **A failed batch is not run again as it was** (the user's decision, 1 January 2027): a flake that passes the second time
  is one nobody fixes. What it costs instead is a search that finds nothing, in which the tasks still land, or for a task alone,
  its builder's word that it did not cause it. Such a task needs no new review, as its change is the one reviewed.

## Rejected

- **GitHub's merge queue**, for that last reason.
- **Waking everyone with comments that `factory` posts**: it posts them as the user, and a session is not told of the
  user's own comments. It was built that way, and nobody woke.
- **The logic in GitHub Actions**: slow to try and hard to test. The workflow only runs the command, which works the same
  by hand.
- **Landing in a job of the batch's own CI run**: it would be the workflow and the command of the batch, which no one may have
  read, that hold the token.
- **An inbox for each builder**, so that CI could wake it: a pull request and a subscription for each, to save the
  orchestrator a message now and then.
- **A service on a server of ours**: it is a machine, a key that pushes to main and a way in for agents to look after, for
  what CI does.
- **The tracker for the state** (projects/be3/guides/tracker.md): it runs on the be3 that main deploys, so a bad deploy
  would stop the landing of its own fix.
- **Driving sessions from code with a person's Claude login**: the consumer terms bar automated access but for what
  Anthropic permits, so the factory holds no such login.
- **Sending back the task whose files failed at once**: a failure is often in code one task changed and another
  broke. It is only verified last, and goes back when it fails alone.
