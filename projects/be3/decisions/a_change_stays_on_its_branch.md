# A change stays on its branch

What was edited in a checkout and is in no version yet belongs to the branch it was edited on.
Moving to another branch leaves it there and shows that branch's own unsaved change, or its
newest version. Moving back shows it exactly as it was left. The checkout keeps one working
change for each branch (`Checkout::changes`), as jj keeps one working commit for each workspace.

Making a new branch takes the change along: that is the way out for work begun on the wrong one.
The list of branches says how many changes on each are in no version, so none is forgotten.

## Why

- Any edit is a commit from the moment it is made, so there is always somewhere for it to stay.
  Nothing has to be put away before a move, and no move can fail or be refused.
- A move that merges nothing makes no conflict, and going there and back changes nothing.
- What was typed on one branch never turns up in what is saved on another.

## Rejected

- Carrying the change along, as git does with a dirty tree: each move merges it onto the other
  branch. A round trip then has to undo a merge exactly, also where it conflicted, a block was
  gone on the other branch, or either branch moved meanwhile. That was
  built, by keeping what each branch's form of the change was to put it back, and dropped: it
  took more to explain than to say that a branch reads as it was left.
- Refusing to move, or asking, while there are unsaved edits: there is nothing to decide.
- Merging a branch's newer versions into its change on the way to it: it would no longer read as
  it was left. It says there are newer ones, and one press brings them in.
