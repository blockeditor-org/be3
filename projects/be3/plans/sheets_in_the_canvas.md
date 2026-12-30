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

The stored types are there: projects/be3/decisions/a_table_is_one_block.md and
projects/be3/decisions/a_formula_is_text_with_ids_in_it.md say how and why. A formula is shown as its text wherever a
cell is, and widths, styles and number formats are drawn by the spreadsheet, but nothing sets any of them.

### 1. One grid for both apps

Depends on: none.

The grid moves out of `be-app-database/src/database_view/root/spreadsheet.rs` into a library crate that both
apps use. It gets selecting a range, typing straight into a cell, the clipboard (also to and from other
programs), fill, resizing fields and undo. A click on a header selects the field; sorting moves to its menu. It works by
the keyboard alone, by touch and with a screen reader, and stays quick with thousands of rows.

- It sets widths (`DatabaseView::change_column`), styles (`DatabaseRow::styles`, `SchemaField::style`) and number formats.
- Text typed where it does not parse is kept as a `String` and marked. The mark is worked out, never stored. `be`
  goes on refusing it, as whoever runs it reads the answer.
- List and board draw only a cell's number format so far; the grid is where the rest is seen.

### 2. Formulas

Depends on: none.

The engine is a crate without a UI. A formula belongs to a field (every row) or to one cell. References are kept
by the ids of table, field and row, shown as names, and typed as names or as A1; copied and filled, those by A1 move
along and names stay. Results are worked out and never saved. A cycle is an error that says so, as is a reference to
what is gone or may not be read. A change works out only what depends on it.

- A1's row numbers are the table's own order, so that A1 names one cell in every view. A sorted view shows numbers out of
  order.
- A cell of its own in a field with a formula wins, and is marked.
- What removes a row or field that is a corner of a range moves the corner inwards in the formulas of the same table.
  Elsewhere the range is an error that says so.
- A total (`ViewColumn::total`) is worked out by the same functions.
- Sorting, grouping and filtering take a formula's result; until then its cell sorts and groups as an empty one.
- A result is shown as the field's type and format say. Who may not read what a formula names sees that in the cell.
- Formulas are neither searched nor written over by a click.

### 3. The Sheets profile

Depends on: steps 1 and 2.

It stands beside Vector and Raster (`CanvasProfile`). A table is a canvas entity that names a database or a view of one, and
the canvas reads and edits that block itself (`RelatedContent`, `LiveContent`). To add: drawing a table by a drag,
growing it from its edges, pointing at cells of any table while a formula is written, lines that show what a cell
reads, and charts of a selection.

- *A table copied on a canvas and pasted is a table of its own*, as in any spreadsheet, with "Paste as link" beside it.
  Tables copied together are copied in one go, so that their formulas point at the copies; `be_host_stack::copy`
  takes one block now.

**One undo step over several blocks** does not exist but for moves of blocks. Nothing of it is saved for good.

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

### 4. The workbook

Depends on: none.

A block that is an ordered list of blocks, with tabs along the bottom, each shown as a rectangle subeditor. Its
own type and app. Whether its tabs are the dock's or plain ones is settled by which takes less and moves well.

## Done when

- A canvas with several linked tables can be edited by the keyboard alone, with lines that show what a cell reads.
- The same table behaves alike in a tab and on a canvas.
- Each visual change has a painting.
