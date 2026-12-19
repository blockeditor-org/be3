# Rows by key: a change touches only what reads it

Depends on: none.

Typing in a text renames its block on every keystroke while its first line is its title, and the
files pane redraws that row. beui does only a screen's work for it; what is left to make O(1) per
change is the apps' data flow, wherever one binding or memo derives a whole list from listings or
content on any change, which breaks "don't rebuild trees to update them".

The graph already tells readers only what changed: be-sdk's `GraphState::set_result`
(`projects/be3/crates/be-sdk/src/graph.rs`) compares each answer with the last by id, `BlockList::ids` and
`BlockWatch::on_order_change` change only when a query's blocks or their order do, and each
block's info is read on its own (`Blocks::info`). file-tree builds its rows in one binding that
reads each child's shape without its name (`Shapes`, `shape_of`), patches a renamed block's rows
in place (`patch`), and keeps the rows in a `KeyedStore` (`projects/be3/crates/be-app-file-tree/src/root/rows.rs`).
A query's answer still arrives and is decoded whole (projects/be3/decisions/graph_answers_are_sent_whole.md).

Measure each step as file-tree was: a `BeuiTest` of the app at 50, 500 and 2,000 items, timing
one change, and counting what it derives; then be-host in release, headless `:dev`, typing into
a text whose first line is its title, with the app thread's CPU per key from schedstat. Put the
counting test in the app.

## Steps

1. **file-tree's containers as memos of their own.** A container sorted by anything but block
   order reads its children's names (`named_shape_of`), so a rename in it runs the whole build,
   as a rename among the sections, Shared, offers, pins, tags and backrefs does, which are read
   with their names too. Make the build one memo per shown container (a section, an expanded
   folder, Unfiled, Recently Deleted, System), each reading that container's ids, sort and pins
   and producing its row keys, with the pane's rows the containers' keys in order. Done when: a rename
   in a folder sorted by name derives only that container's keys and that row
   (`renaming_one_row_of_many_derives_only_that_row` extended to a sorted folder and to a
   section). Crates: be-app-file-tree.
2. **The workspace's tabs.** A tab's title follows its block's name: check whether a rename
   rebuilds every tab's title or the dock's whole list, and if so make each tab read its own
   block. Crates: be-app-workspace.
3. **Chat's message list.** Check whether a new or edited message derives the whole list again,
   and if so key it by message. Crates: be-app-chat.
4. **The database's rows.** Check the list, kanban and spreadsheet views for one change to a row
   deriving every row, and key them. Crates: be-app-database.
5. **The version control history.** Check whether a new snapshot derives the whole history again,
   and if so key it. Crates: be-app-version-control.

For steps 2 to 5, done is either a measurement showing the cost of one change does not grow with
the list, or the fix with that measurement, each in a commit of its own.
