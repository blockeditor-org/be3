# The files pane's rows by key: a rename touches its own row

Depends on: none.

Typing in a text renames its block on every keystroke while its first line is its title, and
the files pane redraws that row. Today the whole pane's rows are derived again for it, which
breaks "don't rebuild trees to update them": in file-tree's own `BeuiTest`, one rename costs
10.7 ms at 50 rows of My files, 45.9 ms at 500 and 154 ms at 2,000 (debug wasm), of which beui's
layout, paint, interaction and accessibility are 1.0, 2.3 and 5.2 ms. beui already does only a
screen's work: the frame that shows the rename measures 24 nodes, places 42, paints 2 and
describes 7 at 50 rows and at 500
(`renaming_one_row_of_many_lays_out_and_paints_only_around_it`). The rest is the app's data flow:

- The host answers a `BlockQuery` with every block it finds, again after each change
  (`GraphState::set_result` in be-sdk's `graph.rs` replaces the query's `Vec<BlockInfo>`), and
  each read clones that list (`BlockWatch::read`, `BlockList::read`).
- file-tree derives every row from every listing in one binding (`create_binding` in
  `crates/be-app-file-tree/src/root/rows.rs`): any listing's change runs `Builder` over every
  section, folder and row (sorts, pins, block types, notes) and sets the whole `Vec<Row>`, which
  the tree then matches against its keys again. The view itself is already keyed
  (`ForEach` over row keys), so it is the derivation, not the view, that is rebuilt.

## The design

Rows are derived per container and per block, each keyed, so a change reaches only what reads
it:

- **Per block.** be-sdk-beui's graph keeps, for each block a query lists, a signal of that
  block's `BlockInfo`, set only when that block's info changed, beside the query's ordered ids,
  set only when membership or order changed. `GraphState::set_result` compares the new answer
  with the last by id (O(n) over the answer, once, in the graph, rather than in every reader).
  A `BlockList` reads the ids; a row reads its block's signal.
- **Per container.** file-tree's `Builder` becomes one memo per shown container (a section, an
  expanded folder, Unfiled, Recently Deleted, System), each reading that container's ordered ids,
  its sort and its pins, and producing that container's row keys. A row's label, icon and badges
  are memos of its block's signal. The pane's row list is the containers' row keys in order,
  which the tree's `ForEach` takes as it does now.
- **What a rename then costs**: the graph's comparison of the answer, the renamed block's
  signal, that one row's memos, and, if the container is sorted by name, that container's key
  memo. No other container or row runs.

## Rejected

- **Listing deltas in the protocol** (the host sending what changed in a query's answer rather
  than the whole answer): it cuts the decode and the comparison too, but it changes the app
  protocol and both hosts' graph serving for a cost that is O(n) once per change, where the
  rebuild is O(n) in every reader with far more work per row. Revisit it if step 4's numbers show
  the decode is a real share once the readers are keyed.
- **Memoising `Builder`'s output and diffing it** (keeping one binding, comparing the new
  `Vec<Row>` with the last): it still runs the whole builder per change, which is the cost.
- **A keyed diff inside `ForEach`**: the view is already keyed; it is not where the time goes.

## Steps

1. be-sdk-beui's graph: per-block signals and per-query ordered ids, set only on change, with
   `BlockList` reading the ids. Test: renaming one block of a listed query notifies only that
   block's readers, and a reorder notifies only the ids' readers.
2. file-tree: per-container key memos and per-row memos in place of the one binding, keeping
   every row the pane shows today (notes, pins, sorts, the guest's view, entering a folder).
   Every existing file-tree test passes unchanged.
3. A test pinning it: renaming one row of 50 and of 500 runs the same number of row derivations
   (a counter in the builder), and `renaming_one_row_of_many_lays_out_and_paints_only_around_it`
   still holds.
4. Measure in be-host: a keystroke that retitles a text, file-tree's share before and after
   (guides/performance.md, Profiling be-host), and whether the graph's decode and comparison
   are now a real share (the deltas above).
5. Other apps with the same pattern: look for one binding or memo that rebuilds a whole list
   from listings or content on any change, and measure each with the same method: workspace-ui's
   tabs (a tab's title follows its block's name), chat's message list, the database's rows, the
   version control history. Fix each that shows O(n) per single change the same way, each in a
   commit of its own.
