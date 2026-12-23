# beui insets: padding a child may reach into

A container's padding is offered to its children as insets, and a `Frame` with `takes_insets`
reaches out over them (projects/be3/guides/beui/core.md, Insets). Styled `Scroll` takes them
always, and so reaches under what covers the window's edges. What is left is the rows.

## Rows

A row whose highlight reaches the sides of its panel while its text lines up with the panel's
padding repeats that padding today. With insets it takes the horizontal ones for its highlight
and pads its text by them.

## Steps

4. **Rows.** Menu rows, list rows and tree rows take horizontal insets for their highlights,
   replacing any padding they repeat from their panel.
