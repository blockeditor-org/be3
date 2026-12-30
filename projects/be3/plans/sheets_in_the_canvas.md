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

### 0. What is to be settled first

The database types wait for this before they are frozen (projects/be3/plans/freezing_block_types.md, step 4).

- A table is three blocks now: database, schema and view. Whether a small one on a canvas of ten should be one
  block, and how one becomes the other, with who may see and edit each.
- How a formula is stored: of a field and of a single cell, what a reference is made of, and what a build
  that does not know a function shows and keeps.
- What of a view a sheet adds: widths of fields, totals, styles and number formats of cells.
- Whether one undo step can group an action that edits several blocks (drawing a table makes some; a paste over
  two tables edits two). If not, its design.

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

It stands beside Vector and Raster (`CanvasProfile`). A table is a canvas entity that names a database view, and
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
