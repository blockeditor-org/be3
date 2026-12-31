# A table is one block, with its fields and one view of its own

`Database` holds its rows, its fields and one `DatabaseView`, whose id is the same in every table
(`Database::VIEW_ID`). Any other view of it is a `DatabaseView` block. A canvas's components, which are in
no table, keep their fields in a `DatabaseSchema` block, of the same `SchemaField`s.

What says how a value reads goes with the table, so a number format will be a field's. What says how the table is laid out
goes with the view: which columns are hidden (`hidden`) and how wide they are (`widths`), a map for each setting, by column. Who may
edit a view's block sets those, and who may edit the table's sets its rows and fields.

## Why

A table was three blocks: a view, the database in it and the schema in that. Deleting the view took the table along, an
export had to start at the view, a change of a field's type and of its cells was two steps to undo, and
version control listed three entries. No table shared its schema.

## Rejected

- Several views in the table: a tab, a folder, a link and a canvas's entity each name a block, and each would need a way to
  name a view within one.
- Turning a view of one kind into the other: they are the same type, shown alike.
- Schemas that several tables share: nobody needs them, and a `#[schema(critical)]` field can add them.
- Widths and number formats in one place: a tab and a canvas would disagree on what a number looks like, or have to be one width.
- An object for each column with all its settings: whoever set the first thing of a column made the object, and undoing that took
  what others set of it since.
