#!/bin/bash
# Moves a branch across the commit that made every id a Uuid.
#
#   across.sh BEFORE TIP ONTO
#
# BEFORE  the commit right before the ids, which TIP already stands on (rebase or merge it first)
# TIP     the branch to move, linear above BEFORE
# ONTO    the ids commit, or anything on top of it
#
# Run it in a clean worktree. It makes the script's part of the change in BEFORE and in each of the
# branch's commits, so that they differ by the branch's own work alone, and cherry-picks those onto
# ONTO, on a detached HEAD. Conflicts are where the branch and the hand's part touch the same lines:
# resolve and `git cherry-pick --continue`. What the script can't convert, the compiler names.
set -e
here=$(cd "$(dirname "$0")" && pwd)
before=$(git rev-parse "$1^{commit}"); tip=$(git rev-parse "$2^{commit}"); onto=$(git rev-parse "$3^{commit}")
[ -z "$(git status --porcelain)" ] || { echo "the worktree is not clean"; exit 1; }
git merge-base --is-ancestor "$before" "$tip" || { echo "TIP does not stand on BEFORE"; exit 1; }
rustfmt +stable --version >/dev/null

converted() { # COMMIT [PARENT]: prints the commit with the script run on COMMIT's tree
  git checkout -q --detach "$1"
  (cd projects/be3/crates && python3 "$here/conv.py" >/dev/null); python3 "$here/tidy.py" >/dev/null
  git diff --name-only -- '*.rs' | while read -r f; do
    rustfmt +stable --edition 2024 < "$f" > "$f.fmt" 2>/dev/null && cat "$f.fmt" > "$f"; rm -f "$f.fmt"
  done
  git add -A
  git log -1 --format=%B "$1" | git commit-tree "$(git write-tree)" ${2:+-p "$2"}
  git reset -q --hard
}
base=$(converted "$before"); last=$base
for commit in $(git rev-list --reverse "$before..$tip"); do last=$(converted "$commit" "$last"); done
git checkout -q --detach "$onto"
git cherry-pick --allow-empty --keep-redundant-commits "$base..$last"
