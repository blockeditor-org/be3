# Undo in folders and the files pane

Depends on: none.

The user decides whether this is built: it is a new feature, and nothing is lost without it.

A folder keeps no steps: `FolderContent` and `WorkspaceContent` are not registered with `undo`
(projects/be3/crates/be-block-content), so their history says `can_undo: false` and Ctrl+Z does
nothing (seen in a test). A file moved, added, renamed or removed in the files pane is put back
by hand.

Registering `undo` alone would be wrong. The files pane shows many containers, and its undo acts
on one, the workspace's block. A drag there from folder A to folder B leaves steps in A and B
only, so Ctrl+Z after it would take back something older in the workspace, perhaps a file added
long ago, which then is in Recently Deleted. The person asked for the drag to be undone.

A start is on the branch `b/undo-moves` (db40a8e17f, not finished): both halves of a move
carry one id in their containers' histories, and an undo that comes to such a step has the whole
move run backwards (`Transfers`), a block that went elsewhere since staying there.

## Steps

1. **The files pane undoes what was done in it, in order.** It remembers which containers it
   changed, latest last, for as long as it is open; its undo and redo go to the last of those, and
   to nothing once they are used up. Done when: a file dragged between two folders in the pane goes
   back with one Ctrl+Z and forward with one Ctrl+Shift+Z, to its place in the order; so do an
   added and a removed file; and undo in the pane never changes what was not changed in it.
2. **Folders and workspaces keep steps.** Depends on: step 1 (on its own, the pane's undo would
   take back the wrong thing). They are registered with `undo`, which adds Undo and Redo to an
   open folder's bar. Done when: both work in an open folder, and a move takes one undo in either
   of its folders.
