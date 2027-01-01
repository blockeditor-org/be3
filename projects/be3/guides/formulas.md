# Formulas

A formula belongs to a column of a table, for every row, or to one cell. Two crates hold what there is, and no app
uses them yet (projects/be3/plans/sheets_in_the_canvas.md):

- `be_type_database::formula` is how one is stored: a `Formula` is a list of pieces, text as it was typed and references by id.
- `be-sdk-formula` has no UI and knows no block. A `Book` holds the tables (`set_table`, `set_row`), reads what is typed
  (`read`), shows it with today's names (`show`) and gives what a cell comes to (`value`).

## What a text means

The list of texts and their results is `the_grammar_is_as_recorded` in be-sdk-formula. **What one means never changes.** New syntax is only
what was an error before, and a function that is to do something else gets another name.

- **Operators**, from the one that binds least: `= <> < > <= >=`, `&`, `+ -`, `* /`, `^`. All go from the left, `^` too. A sign before an
  operand binds tighter than any of them, so `-2^2` is 4, and a `%` after it tighter still.
- **Blanks** are 0 to arithmetic and equal to an empty text, not to 0. `TRUE` is 1. A text that reads as a number is that number to
  arithmetic, and functions over many values skip it, as they do whatever is not a number.
- **Dates** plus a number are days later, and a date less another is the days between, a blank less a date a blank. A text such as `"2026-03-01"` is a date beside one.
- **Names** are compared whatever their case, as texts are. One that isn't a single word, or reads as an A1, stands in `[` and `]`.
  `Column`, `Table.Column`, `Column.Choice`, `Table.Column.Choice`, `A1`, `A1:B3`, `C:C`, each of those after `Table.`, and `$` in them. A
  column's name wins over an A1, so an A1 shown in a table that has since got a column of that name reads as the column if it is typed
  again. In a table of two columns `Table.Name` is the second cell of the row whose first says `Name`.
  Two tables, columns or choices of one name are told apart by a number, `Costs (2)`.
- **A column of the formula's own table** is all its rows where a function takes many (`Function`'s signature says where), and this row
  elsewhere. That is settled as it is typed and stored (`FormulaRows`). One of another table is always all its rows.
- **Lists** are worked with value by value, `SUM(Each * Seats)`. A cell holds one value, so a list of several is `#MANY`.
- **A word that named nothing as it was typed** stays a word, and nothing of its formula is worked out.
- **`IFERROR`** catches no error of a formula this build can't read (`#NAME`, `#SYNTAX`, `#INCOMPLETE`, `#LIMIT`), whether its own or that of a
  cell it reads: a later build may read it, and would come to something else. It catches neither what is still loading nor what this
  person may not read.

## Working it out

- What a formula depends on is what it names, whatever branch its result takes, so whether it is a loop never changes with the
  values. Every cell of a loop is `#LOOP`; those that only read one pass it on.
- `set_table`, `set_row` and `set_today` return the cells whose result no longer holds: those that were worked out and depend on the change.
  One that nobody asked for since is not among them.
- Cells are worked out in an order, never by recursion: a column may be one chain of thousands of rows.
- An error says what is wrong in `Error::message`, and a cell shows its `code`.
