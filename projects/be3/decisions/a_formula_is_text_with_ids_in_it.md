# A formula is text with ids in it, and what a word refers to is settled as it is typed

`Formula` is a list of pieces: `Text`, or a reference to a column, a cell or a range by the ids of table, field and
row. A cell's own is `Cell::Formula` in the row's `values`, a field's is `SchemaField::formula`. Results are never saved.

- A word that names something as it is typed becomes a reference. Any other stays text for good, and is an
  error: no build looks for a name in a text, so it never comes to mean what is named so later.
- The text is in one form whatever the language it was typed in (`Formula`'s own documentation).
- What a text means never changes. New syntax is only what was an error, and a function that is to do something
  else gets another name.
- `rows` of a column says whether it is this row or all, as it was typed: a build that does not know the function
  around it could not tell.
- A reference of a newer version makes its cell unread, and leaves the other cells to be edited. A function a build does not know is a word in
  the text, which it can still show and edit.
- Deleting a table leaves the formulas that name it, which say that it is gone; what replaces it is put in them.

A range names its two corners alone. Where one is deleted from another table it is an error, as that table's edit
does not reach the formula. A later build can mend that by an addition: a table that remembers where a row it lost
stood. Ranges broken before stay errors.

## Rejected

- A tree: it would freeze the grammar, need a variant for each operator, nest as deep as the formula (a register nests at most
  32 levels), and could not be read by a build that lacks one part.
- Text alone, with names in it: a new name breaks it, or changes what it means.
- A cell with both a value and a formula: two people could leave one of each.
