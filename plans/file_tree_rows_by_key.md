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
- **Per container** (not built: steps 2 and 3 were built differently, as Steps says). file-tree's
  `Builder` becomes one memo per shown container (a section, an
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

Steps 1 to 3 are built. Step 1 is be-sdk's graph telling `BlockWatch::on_order_change` only
when a query's blocks or their order change, and `BlockList::ids`. Steps 2 and 3 are built
differently from the design above. The build stays one binding, but it reads a container's
children by their ids (`Clock::children`) and each child's *shape*: its info without its name
and sizes (`shape_of`, a memo per block in `Shapes`). `describe` reads the graph untracked. So
a rename does not run the build. Each block's own binding sets just the name-derived fields of
its rows and where its children's inspection names it (`patch`), and the rows are a
`KeyedStore`, which the build reconciles and `Tree::row` reads one item of.
`renaming_one_row_of_many_derives_only_that_row` counts the rows derived for one rename, at 50
rows and at 500.

What reads the rows reads their places (`Tree::outline`, set only by a build) and the rows it
shows (`Tree::find`): zoom, the toolbar, the menus, the tiles and a pending rename. Only the
filter, while one is typed, and a drag over the tree still read every row (`Tree::rows`).

In file-tree's `BeuiTest`, built natively in debug, a rename took 19.4, 35.5 and 156 ms at 50,
500 and 2,000 rows before. It now takes 3.1, 5.6 and 15.0 ms. What still grows with the rows:

- A container sorted by anything but block order reads its children's names (`named_shape_of`),
  so a rename in it runs the build, as a rename among the sections, Shared, offers, pins, tags
  and backrefs does, which are read with their names too. The per-container memos of the design
  would confine that to the one container.
- The graph still compares each answer whole (step 1). That is the decode and comparison the
  rejected deltas would cut.

Step 4, measured in be-host (release, headless `:dev`, a workspace of 66 rows, x and BackSpace
typed into a text whose first line is its title, per-thread CPU from schedstat): before steps 2
and 3, file-tree took 12.9 to 13.8 ms of CPU a key. It now takes 5.3 to 6.4. The build ran for
every keystroke even with the rename patched: a container's sizes change with every edit inside it
(My files' `tree_size`), and the roots' listing and each section's pins (its settings, read through
the graph) read that info whole. The roots, Shared, offers, pins, tags and backrefs are now read
through `Shapes` too (`named_shape_of`, which keeps the name), and each section's pins are a memo of
their own. A profile of file-tree's thread now shows no build, and the rest is the graph taking in
each changed answer whole: decoding every `BlockInfo` of a query (`BlockValue`/`BlockInfo`
deserialize, `GraphState::set_result`, `announce`). That is the share the deltas would cut, and it
grows with the rows.

5. Other apps with the same pattern: look for one binding or memo that rebuilds a whole list
   from listings or content on any change, and measure each with the same method: workspace-ui's
   tabs (a tab's title follows its block's name), chat's message list, the database's rows, the
   version control history. Fix each that shows O(n) per single change the same way, each in a
   commit of its own.
