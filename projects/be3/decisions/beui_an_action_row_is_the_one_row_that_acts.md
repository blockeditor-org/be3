# An action row is the one row that acts

A row that does something when it is pressed is a styled `ActionRow`: a button
shaped as a row. A row that is chosen among others is an item of a
`Collection`. There is no third component between them, as `ListRow` was, and
no `SettingsLink`. Rows that act laid out beside each other, as tiles, are
`ActionGridRow`s in an `ActionGrid`: the same row, whose grid does what none of
them can alone.

## Why

- `ListRow` was kept apart from `ActionRow` because a list row is selected and
  walked with the arrow keys. `Collection` does both now, for a whole list.
  Every `ListRow` left stood alone, was never selected and acted when pressed:
  a button that read as a list box option.
- What then told the two apart was their height, which is not a caller's to
  choose. A row is as tall as its density says: as a menu's item, or tall
  enough to tap under `Density::Comfortable`, which a phone's frame, a sheet
  and a narrow or touched dialog provide. An `ActionRow`, a row of a
  `CollectionList` and a menu's item measure the same, from one place in code
  (`RowSize`), so they line up wherever they are beneath each other. A menu
  that drops down is for a mouse, so its items are compact whatever is around
  it; a finger's menu is a sheet, whose rows are tall.
- A `SettingsLink` was a row with a chevron. The line above it and the mark
  while a setting is changed are its place's, so a `GroupedRow` around an
  `ActionRow` draws them, as a `SettingsRow` draws its own.
- What else can be done with what a row is of goes beside it, in a
  `RowWithControls`. A button within a button is not allowed on the web, and a
  screen reader does not find it. The wrapper is a component of its own rather
  than a prop of `ActionRow`, so that a name given to the row (`@test_id`)
  names the button.
- Tiles are one Tab stop that the arrows walk as they lie, which takes a
  component around them all: a Tab stop each would put a dozen presses of Tab
  before what comes after. A press on one leaves the keyboard where it is, in
  the name typed above them, or a phone's would start to close under the finger.
  An `ActionRow` by itself takes the focus it is pressed with, as any button.

## Rejected

- A size prop. Each caller would pass one to keep its looks.
- A selected state on `ActionRow`: one name would hide two behaviours.
- `children` for every row. They are for a face that the label, detail, glyph
  and trailing mark cannot say (a highlighted match, a picture), and the label
  then says all of it.
