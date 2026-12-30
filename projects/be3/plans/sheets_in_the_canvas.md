# Sheets in the canvas

Depends on: none at the plan level; see each step. Neither this plan nor
projects/be3/plans/simpler_subeditors.md waits for the other.

## Goal

The infinite canvas gets a **Sheets profile** that draws and edits database tables itself, with code it
shares with the database app. A good spreadsheet needs its tables closer together than separate editors
can be, such as formula lines between them, so one app draws them all.

- **A sheet is a database.** It has rows and named, typed fields, and can still be seen as a board or a calendar.
  Anything can be typed anywhere: a value that doesn't suit its field is kept and marked.
- **The canvas holds many small sheets**, which grow in place, beside text, drawings and charts.
- **A workbook** is an ordered list of blocks with tabs along the bottom. The same sheet can be on a canvas
  and in a tab at once.
- **Formulas use names.** Within `SUM` and its like a field is every row, elsewhere it is this row. A1 works too.
  Both are stored by id, so sorting and renaming break nothing.

## Steps

### 0. The stored types

Depends on: the user's word on the three questions at the end of this step.

The database types change to what follows, and are frozen after (projects/be3/plans/freezing_block_types.md, step 4).
Names are of the types in `be-type-database`.

**One block for a table.** `Database` holds its rows, its fields (`fields: List<SchemaField>`, `title`) and one view
of its own. `Database::schema` goes.

- *Its own view* is a `DatabaseView` whose `database` is none. A `Model` nests only through a `List`, so it is a list
  of one item with a derived id. More are not kept there: a tab, a folder, a link and a canvas's entity each name a
  block, and all of them would need a way to name a view within one.
- *Any other view* is a `DatabaseView` block, as now: a tracker's board beside its list, one with its own name
  or place, or one of somebody who may only read the table. Nothing is converted from one kind to the other.
- *The schema block stays for canvas components* (`Component::schema`), which have no table. It holds the same
  `SchemaField`s. No database shares one today: the app, the calendar and `be` each make one per database.
  Sharing could be added later as a `#[schema(critical)]` field.
- *Sharing* loses nothing: access is inherited from the parent and a lower grant never reduces it, so whoever may edit
  the rows may edit the schema below them already. The table becomes the parent. Now a view is, so deleting
  the first view takes the table along, and `exported_whole` has to start an export at it. Both go away. Somebody given
  only a view block of a table they may not read is told so.
- *A field's type and its cells change in one edit*, which is one step to undo. Over two blocks it cannot be.
- *Version control* has one entry for a table in place of three, and merges it object by object as before.
- *On a canvas and in a tab* it is the same block, so both show one another's edits and share one undo history.
- *`be`* reads one block in place of two, makes a tracker as one and a view, and finds inverse columns by the databases that
  name this one, not by the parents of schemas that do. Row ids, prefixes, pages and links are untouched. Nothing in the
  trackers speaks against it. An edit of the fields becomes a commit of the large block, but saves only the parts it changes.
- *A copy* of a canvas or a table takes its tables along with new ids, and the references between them follow
  (`transfer::renumber` swaps ids in the bytes). A template is such a copy.

**A formula is text with ids in it**, not a tree: a list of pieces, `Text` as typed or a reference.

- A tree would freeze the grammar, need a variant for each operator, nest as deep as the formula (a register nests at most 32 levels),
  and be unreadable to a build that lacks one part. As pieces, what a build cannot work out it can still show and edit.
- *Text* is in one canonical form whatever the person's language: English function names, `.` for decimals and `,`
  between arguments. **What it means is frozen**: precedence, and what each function does. New syntax is only what was an
  error before, and a function that is to do something else gets another name.
- *A function or operator a build does not know* is a name or a sign in the text. The cell says which it does not know, as
  do those that read it, and the formula is kept as it is.
- *A reference* is a variant of an enum that grows. One from a newer version makes that cell's entry unread and leaves the
  other cells editable; in a field's formula it locks the field. The first are:
  - `Column { table, field, rows: This | All }`. Which rows it means is stored as it is typed (all within `SUM` and its like,
    this one elsewhere), as a build that does not know the function could not tell.
  - `Cell { table, field, row, column_moves, row_moves }`, typed as A1. The last two are what `$` turns off, and say
    what a copy or a fill moves.
  - `Range { from, to }`, two such cells of one table and all between them in the table's own order of rows and fields.
    What removes a corner moves it inwards in the formulas of the same table; elsewhere the range is an error that says so.
- `table` is a `BlockRef`, none for the table the formula is in. So references are found, watched and swapped as any other
  is. `child_edit` handles `Replace` in formulas, and leaves them alone on `Delete`: they say that the table is gone.
- *A name that is nothing* stays as text and is an error; it never comes to mean a field that is named so later.
- *Another workspace* is only another block, read with the reader's own access. Who may not read it sees that in the cell.
  Results are never saved, so none leaks through one. *Another organization* cannot be named; a paste from there leaves the
  reference as text, which is an error.
- *Where it is kept*: a field's as `SchemaField::formula`, a register. A cell's in the row's `values`, whose value
  becomes an enum that grows, `Cell`: `Value(DatabaseValue)` or `Formula(Formula)`. So a cell never holds both, and a
  filter's value, a field's default or a component's cannot be a formula. A cell of its own in a field with a formula wins, and is marked.
- *Two people editing one formula*: it is set whole. Live, the later one stands; offline, it is a conflict as for any register.
  Half of each would be a formula nobody wrote.

**Where the looks are kept.** What says how a value reads goes with the table; what says how it is laid out, with the view.

- *Widths and totals: the view.* `columns: List<ViewColumn>` with `column`, `hidden`, `width` and `total`, each item's id
  derived from its column. It replaces `hidden`; as fields of an object, two people's changes to one column both stay.
  A total is a function's name, the same names formulas have. A formula reads a sum by `SUM`, never a view's total.
- *Number formats: the field*, in `SchemaField` beside `minimum`, so that a tab, a canvas and `be` agree.
- *Styles of cells: the row*, `styles: Map<Uuid, CellStyle>` by field: bold, italic, alignment, colours by name
  (`ChoiceColor`, to suit light and dark) and a number format that wins over the field's. They go along when a row moves or is
  copied, and go when it does. A field has a `CellStyle` too. An entry is set whole, so of two people who style one cell offline one wins.

**A value that does not suit its field** is allowed by the shape already: a row's `values` ask nothing of the field's
type, a changed type leaves them as they are, and `cell` hands them on. The mark is worked out, never stored. To be done:
- text typed where it does not parse is kept as a `String` (`parse_cell_value` answers none);
- `DatabaseRow::cell` hands on a value in a relation, which it hides now, where there are no links;
- a choice whose option is gone is shown as such, not as blank (`database_value_text`).

**One undo step over several blocks** does not exist but for moves of blocks. Nothing of it is saved for good, so the
freeze does not wait for it.

- *Drawing a table needs none*: the canvas's edit names the new block, and undoing that puts the table in the trash.
  Redoing it brings it back.
- *For a paste over two tables, or cells moved between them*, the move's step (`History::record_move`, `Changed::Moves`,
  `Transfers`) is made general: an `Act` has an id and the blocks with a part in it, and a move of blocks is an act that also names those.
  An editor begins it in each block under one id. The canvas keeps a step for it even where it edited
  nothing itself, so its Ctrl+Z goes in the order things were done.
- An undo in any of the blocks answers with the act, and the host steps each part wherever it stands in its block's history. All
  is asked first: if a block cannot be reached, may not be edited or lost its steps, nothing changes and the person is
  told why. What others changed since stays, as for any undo.
- A crash between two parts leaves one taken back and the other not. Steps are gone after a crash, so that is not repaired, and
  nothing is lost: both tables hold what they show.

**To be answered by the user**

1. *Pasting a table on a canvas*: a table of its own, or the same table again? A copy of a block is a reference
   today. Recommended: its own, as in any spreadsheet, with "Paste as link" beside it. Tables copied together
   must be copied in one go for their formulas to point at the copies; `be_host_stack::copy` takes one block now.
2. *A1's row numbers*: the table's own order, or what the view shows? Recommended: the table's own, so that A1 names one cell in
   every view. A sorted view then shows numbers out of order.
3. *Databases that share one schema* go, until somebody needs them. Recommended: yes.

### 1. One grid for both apps

Depends on: step 0 for widths and styles.

The grid moves out of `be-app-database/src/database_view/root/spreadsheet.rs` into a library crate that both
apps use. It gets selecting a range, typing straight into a cell, the clipboard (also to and from other
programs), fill, resizing fields and undo. A click on a header selects the field; sorting moves to its menu. It works by
the keyboard alone, by touch and with a screen reader, and stays quick with thousands of rows.

### 2. Formulas

Depends on: step 0.

The engine is a crate without a UI. A formula belongs to a field (every row) or to one cell. References are kept
by the ids of table, field and row, shown as names, and typed as names or as A1; copied and filled, those by A1 move
along and names stay. Results are worked out and never saved. A cycle is an error that says so, as is a reference to
what is gone or may not be read. A change works out only what depends on it.

### 3. The Sheets profile

Depends on: steps 1 and 2.

It stands beside Vector and Raster (`CanvasProfile`). A table is a canvas entity that names a database or a view of one, and
the canvas reads and edits that block itself (`RelatedContent`, `LiveContent`). To add: drawing a table by a drag,
growing it from its edges, pointing at cells of any table while a formula is written, lines that show what a cell
reads, and charts of a selection.

### 4. The workbook

Depends on: none.

A block that is an ordered list of blocks, with tabs along the bottom, each shown as a rectangle subeditor. Its
own type and app. Whether its tabs are the dock's or plain ones is settled by which takes less and moves well.

## Done when

- A canvas with several linked tables can be edited by the keyboard alone, with lines that show what a cell reads.
- The same table behaves alike in a tab and on a canvas.
- Each visual change has a painting.
