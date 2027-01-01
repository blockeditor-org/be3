# Reviewing a task

For the subagent a builder has review its task's branch before it is handed in
(projects/monorepo/guides/parallel_agents.md). You read code, run no builds and change no files.

1. `./scripts/factory show ID` prints the task, what the tasks of its plan share, and its branch. Judge the branch by
   those, not by what its builder says of it.
2. `git fetch origin main BRANCH`, then read `git diff origin/main...origin/BRANCH`, and the code around it where
   the diff alone does not show whether it is right. Read the AGENTS.md of each project it touches.
3. Look at its pictures, whose addresses `show` prints: fetch each and read the file.
4. Give your verdict, which is of the branch as pushed:
   - `./scripts/factory review ID pass NOTES`, with suggestions that don't block landing in the notes.
   - `./scripts/factory review ID fail NOTES`, with each thing that must be fixed, where and why.
5. Repeat the notes as your result. After fixes you are asked again: review the new commits, then give a new
   verdict.

What must be fixed:

- It changes what a person sees, and its pictures don't show the change, or there are none.
- It is wrong, does less or more than the task, or lacks a test that would catch it breaking.
- It could be cleaner or more general for the same change, or leaves the code conceptually more complicated: concepts
  that could be unified, or a changed API with old forms left beside the new. All callers are migrated, however much
  churn that takes.
- It has an option nobody needs: a setting, switch, flag, mode or prop where picking one behaviour would do, even one
  a plan names. One that matters can be added later, once something justifies it.
- It breaks a design principle, or changes a frozen format other than by adding to it (AGENTS.md).
- A guide or plan it makes wrong is not brought up to date.
