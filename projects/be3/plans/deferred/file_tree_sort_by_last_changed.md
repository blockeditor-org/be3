# The file tree sorted by when a block last changed

Depends on: none.

Set aside until the user picks it up.

The file tree sorts a container's children by name, kind, when each was made (its UUIDv7 id)
and size (`projects/be3/crates/be-app-file-tree/src/root/arrange.rs`, `Sort`), but not by when each last
changed: `BlockInfo` carries no such time. The server knows when it took each commit, so the
graph could carry the time of a block's newest one (or of its subtree's, as `tree_size` counts
its subtree) and the files offer "Recently changed" beside "Newest first". An edit changes it, so
it belongs in a watch of its own beside `BlockSubject::Sizes`, asked for only while sorted by.

- The time is the server's, as a log entry's arrival is, so no author can choose it.
- A change in a block the account cannot read still moves it: decide whether that leaks
  anything a row does not already show.
- Done when: the sort, and a test that a block changed moves to the top.
