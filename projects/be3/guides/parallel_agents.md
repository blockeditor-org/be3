# Parallel subagents in be3

What a pool working on be3 does beside projects/monorepo/guides/parallel_agents.md: its branches are
reviewed, and what is left over goes into its backlog.

## Review

- Reviewers are subagents on the coordinator's VM (the Agent tool), one per branch. They read
  code and run no builds, so they don't count against the builder limit. The coordinator's
  verify worktree and theirs share one VM.
- The coordinator sends a finished branch to review before it lands it, and notes the branches
  in review in its state file. The integration branch takes only work that passed.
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
  projects/be3/plans/backlog.md.

## Flaky tests

- Keep every known flake in projects/be3/plans/backlog.md item 60, and add the fix for a new one there
  as well as to the queue.
- A builder whose only failure outside the crates its task touched is one of those says so in the
  report and carries on.

## The builder's task

- Remove the step the task finishes from its plan in projects/be3/plans/, in the same branch, and fix
  the `Depends on:` lines that named it. Don't write other plan items; put them in the report.
- Run host tests filtered as projects/be3/guides/testing_a_gui.md says, and accept the paintings the
  change needs with `--update`.
