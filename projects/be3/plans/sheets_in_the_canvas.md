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

A table is one block already: projects/be3/decisions/a_table_is_one_block.md. The spreadsheet draws a column as wide as
its view says, and nothing sets that yet. What steps 1 and 2 store is added to frozen types: a new kind of cell value locks
only its cell in an older build, a new field of `SchemaField` leaves the column to be used there, and one that is
`#[schema(critical)]` locks the column.

### 1. One grid for both apps

Depends on: none.

The grid is in `projects/be3/crates/be-sdk-database-view`, which the database app shows its tables with. It gets
selecting a range, typing straight into a cell, the clipboard (also to and from other programs), fill, resizing fields
and undo. A click on a header selects the field; sorting moves to its menu. It works by the keyboard alone, by touch
and with a screen reader, and stays quick with thousands of rows.

- It sets widths (`DatabaseView::widths`).
- Text typed where it does not parse is kept as a `String` and marked. The mark is worked out, never stored. `be`
  goes on refusing it, as whoever runs it reads the answer.
- `DatabaseRow::cell` hands on a value in a relation, which it hides now, where there are no links. A choice whose option is
  gone is shown as such, not as blank (`database_value_text`).

**Styles** are stored from here on: bold, italic, alignment, colours by name (`ChoiceColor`, to suit light and dark) and number formats
(percent, currency, decimals, grouping). A cell's are the row's, so they go along when it moves or is copied, and a field has its own
for all its cells, which a cell's win over.

- Each part of a style (its weight, its colour, its number format) is an entry of its own, so two people who style one cell at once
  both have what they set.
- A number format an older build does not know locks neither the cell nor the column: it draws the number plain.
- The style of a column is not critical, for the same reason.

### 2. Formulas

Depends on: none.

The engine is there, be-sdk-formula, and how a formula is stored, `be_type_database::formula`
(projects/be3/guides/formulas.md). No table holds one yet, and nothing of it is frozen: it is once a table holds one, the grammar with it.

**Left to store it.** A cell's is a further kind of `DatabaseValue`, a field's a critical field of `SchemaField`, each set whole.

- A copy's formulas name the copy (`Formula::relinked`, from `child_edit`). Deleting a table leaves the formulas that name it, so a
  `BlockRef` in one is no reason to drop it. A paste from another organization leaves the reference as text.
- Whoever deletes a row or a field sets the table's own formulas to `Book::without`, in the same step, which moves the corner of
  a range inwards.
- Whoever shows a table puts it and each table its formulas name in a `Book`, those that are gone or may not be read too, with the
  fields in the table's own order and the inverse columns after them. Before a typed formula is read, every table it could name has to be there.

**Settled:**

- *A cell named in a field's formula* is that one cell in every row, by its id, with or without a `$`. What follows the row is a column.
- *`This`* is only ever of the formula's own table. A column of another is all its rows.
- *`=A10` before there is a tenth row*: `Book::read` says how many rows the table needs (`Typed::needs`). Whoever keeps the formula makes them in
  the same step, as `Database::set_cell` does for a cell past the end, and reads it again. In a table they may not edit, or over 1,000 rows
  on, it stays a word and an error.
- *Blank rows at the end stay* when a cell is cleared if a formula of the table itself names one, or if another table refers to this one
  at all: its formulas may, and are not at hand. A few blank rows are less than a broken formula. `Database::set_cell` is told which.
- *A cell with several links* is a text of their names.
- *An error of what this build can't read*, a word, a function or the syntax, is not caught by `IFERROR`, unlike in the design, nor when it is
  another cell's: a later build that reads it would come to something else.
- *A loop* is one whichever branch is taken, unlike in the design, so that it does not come and go with the values.

What it does where it is shown:

- A1's row numbers are the table's own order, so that A1 names one cell in every view. A sorted view shows numbers out of
  order.
- A word that named nothing must not look like a reference (`SpanKind::Unknown`).
- A cell of its own in a field with a formula wins, and is marked.
- *Totals* below a column are kept by the view, a map like `widths`: the name of a function, worked out by the same engine over the rows shown.
- Sorting, grouping and filtering take a formula's result.
- A result is shown as the field's type and format say. Who may not read what a formula names sees that in the cell.
- Formulas are neither searched nor written over by a click.

A first form of the types and of how a formula and a style are drawn, from before these points, is commit 00ca2c1ad7
(`b/one-block-tables-8`).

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
