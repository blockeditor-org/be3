# Sheets in the canvas

Depends on: none at the plan level; see each step.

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

A table is one block already: projects/be3/decisions/a_table_is_one_block.md. The grid both apps share is beui's
`DataGrid`, with a table put in it by `projects/be3/crates/be-sdk-database-view` (`grid::Grid`), which the database app shows its tables with,
and `styles::CellStyles` sets how its cells look (`be_type_database::style`). A new kind of cell value locks
only its cell in an older build, a new field of `SchemaField` leaves the column to be used there, and one that is
`#[schema(critical)]` locks the column. Formulas and totals are in it too (projects/be3/guides/formulas.md), and the crate's `bar` has what a bar
beside the table shows of a cell's formula.

### 3. The Sheets profile

Depends on: none.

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
