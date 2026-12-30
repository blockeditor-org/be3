# A table is one block, with its fields and one view of its own

`Database` holds its rows, its fields and one `DatabaseView`, whose id is the same in every table
(`Database::VIEW_ID`). Any other view of it is a `DatabaseView` block. A canvas's components, which are in
no table, keep their fields in a `DatabaseSchema` block, of the same `SchemaField`s.

What says how a value reads goes with the table: a field's and a cell's `CellStyle`, number formats among
it. What says how the table is laid out goes with the view: `DatabaseView::columns`, each `ViewColumn` with
an id made from its column, so that two people who change one column change one object.

## Why

A table was three blocks: a view, the database in it and the schema in that. Deleting the view took the table along, an
export had to start at the view, a change of a field's type and of its cells was two steps to undo, and
version control listed three entries. No table shared its schema.

## Rejected

- Several views in the table: a tab, a folder, a link and a canvas's entity each name a block, and each would need a way to
  name a view within one.
- Turning a view of one kind into the other: they are the same type, shown alike.
- Schemas that several tables share: nobody needs them, and a `#[schema(critical)]` field can add them.
- Widths and styles in one place: a tab and a canvas would disagree on what a number looks like, or have to be one width.
