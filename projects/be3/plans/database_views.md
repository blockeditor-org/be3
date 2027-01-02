# The database's views

Depends on: none at the plan level; see each step.

## Goal

The database app (`projects/be3/crates/be-app-database`) shows a table as a list, a board, a calendar, a chart or a spreadsheet. Each
works, and each puts its own controls in its own places before the first row. They are laid out anew:

- **One's own rows are what one sees first.** One line of controls stands above them, 48 high wide and 52 on a phone.
- **What every kind does the same stands at the same place.** Going from a board to a calendar changes what is below the line, and nothing in it.
- **Each kind is good at what it is for**, and shows something with no set-up.
- **An empty one says what to do**, and has the button for it.

The design was made as working mock-ups: https://claude.ai/artifact/LkJekvLu5NAQjFtWfUQvEW, private to the user, so it opens
only for a session on their account. Nothing below needs it.

## What is wrong now

Seen in paintings of each kind with 0, 5 and 2,000 rows and 3 and 15 fields, 1280 wide and on a phone of 390 by 800.

- **The frame.** Two lines and 80 px wide, three lines and 180 px on a phone. The table's name repeats its tab. A new view is always a list
  and called "View 2", no view says of which kind it is, and its kind is one of ten things behind Display. Going to another view opens another block in
  another tab. Filter is a line below the search, and sorting is in Display.
- **Values.** Dates read `2026-03-01`. A new choice is grey, so all of them are. Each row begins with a code such as `7S7DEQ` though the table has no prefix.
- **List.** Values stand where the one before ends, so nothing lines up. With 15 fields they push the name out and run off the window. The value the rows
  are grouped by is said in each of them.
- **Board.** Columns of a fixed width stop short of the page. A card shows every field, and a long text is drawn over the card's edge.
- **Calendar.** Six weeks whatever the month needs, every event the same solid blue, a week that opens at midnight. A phone's has five lines of controls
  and shows two letters of each event. Nothing says that rows without a date are left out. Day, week or month is forgotten as it closes.
- **Chart.** Points only, one sentence ("Choose X and Y fields…") until two fields were picked, and axes that end at the largest value.
- **Table.** "Select a cell" stands in a bar above the heading, the lines end where the rows do, and choices are plain text.
- **A row's page.** A box around every value, the empty ones too, and a button before one can write. On a phone it is the lower half of the window.
- **Fields.** A card each with arrows and a bin. On a phone one choice field is taller than the window.
- **Nothing there.** "Nothing here yet.", "Choose a date field to use the calendar view.", or a blank board.

## The frame

**The line**, from the left: the views as tabs, each with the icon of its kind and its name, then `+`. At the right: search, filter, how it is
shown, and New. Search is an icon that opens into a field in its place. The title is gone: the tab has it. Nothing counts the rows while all are shown.

- The tab of the view one is on opens the view's menu: its name, Duplicate, Delete. The table's own view, now "All", goes by its
  kind and has only Duplicate: a view's name is its block's, and this one's block is the table.
- `+` asks for a kind and makes the view at once, called after its kind ("Calendar", then "Calendar 2").
- **Views change in place.** They stay blocks of their own (projects/be3/decisions/a_table_is_one_block.md); the editor of a table or of a view
  shows whichever of the table's views is picked, by reading that block. Which one is the tab's own state, as where it is scrolled to. Opening
  a view's block from the files or a link shows the same frame with that view picked.
- On a phone the tabs are one button, the view's icon, name and an arrow, which opens a sheet: the views, New view, Change this view. Search takes the whole line, with Cancel.
- More tabs than fit scroll sideways. They never wrap.

**What is left out or reordered is said**, in one line below that is not there otherwise: a chip for each filter and for the order, each with an x, and "13 of 240
rows". A search counts as a filter here.

**Filter** is a panel with each choice and check box as buttons that are on or off. Its last line adds a condition on any other field, as today's
filters are. **How it is shown** is a panel too: the kind (five tiles), then only what that kind has, then the fields shown, one line each with an eye, and
Change the fields. A list and a board have what they are grouped and ordered by, a table its order, a calendar the field a row starts by and the one it ends by, and
a chart nothing, as it says it above itself. Panels are popovers wide and sheets on touch, as all are.

**New** makes the row, filled in as the filters ask, and opens its page with its name to be typed. Each kind has a New of its own where the row
will stand: at the end of a group or a column, on a day, on the last line of the sheet.

What the app says now of a view it can't show whole stays: one from a newer version, a damaged one and one whose table is out of reach have their words in the place of
the rows, under the line, and where one may only look, New and what else would change something is left out.

## Values

One function in `be-sdk-ui-database` writes each kind of value, for every view.

- A date within a day of today is Yesterday, Today or Tomorrow; in this year "16 Mar", else "16 Mar 2027"; its time after it. What is typed and searched for stays as it is.
- A date that has passed is in the danger colour only in a table that has a closed choice, in a row that is in none, and only the date a calendar starts
  rows by (`calendar_start`, else the first date field). It has passed when the row's end has, where the view has a `calendar_end` and the row a value there.
- A new choice takes the first colour that none of its field has, grey last.
- The choice that says how far a row is (the field that has a closed choice) has a ring in front: empty for the first, filled for a closed one, half for those
  between. So it can be told without its colour, and on e-paper. Other choices are chips.
- A row's id shows only in a table with a prefix, small, after the name. The prefix is set at the foot of the fields, as is said there which other
  databases of the workspace have the same.

## The fields a view shows

A spreadsheet shows every field. A list and a board show the first four after the name, without the one they are grouped by, until somebody says
otherwise. What was set of a column wins: `hidden` of `DatabaseView` becomes `shown`, a map from the column to a bool, as
`widths` is one. So a field added later comes up in a spreadsheet and not on fifty cards, and a view changed to another kind isn't a wall of values.

## The kinds

A kind takes the first field that suits it: a list and a board the first choice, a calendar the first date, a chart the first choice. A table with no such field gets a
sentence and a button that adds one: "A board has a column for each choice" and "Add a Status", "A calendar needs a date" and "Add a date".

### List

Groups with their rows, for reading many at a time. Wide, a row is 36 high: the ring, which a press changes, the name, and the fields as columns that line up at the
right, numbers at their end. Where they don't all fit, the last fields go, and the name keeps at least 300. On a phone a row is two lines of 58 together:
the name, then up to three values in one muted line.

The heading of the group one is in stays at the top. Closed groups are folded at first. Empty groups are left out but for the first
(`list_shows_empty_groups` goes). The last line of each group is New; Enter in a new row's name goes on to the next. Rows are dragged within and between groups.

### Board

Columns share the page between them, 220 to 400 wide, and scroll sideways once they don't fit. A card has its name and up to four values that are set, and wraps the name rather than cut it. A column of
a closed choice is a strip 42 wide with its count, which takes dropped cards, and a press opens it. On a phone a column is 322 wide with the next one looking in, and a swipe settles on one.

### Calendar

Five views, a step apart: **day, week, month, year, years**. One line of its own: what is shown ("March 2026"), before and after, Today; at the right "No date 2" and the five, which are a menu on
a phone. There, a swipe goes before and after. Weeks begin on Monday, as in beui's date picker: its `FIRST_WEEKDAY` is the one place that says so.

- **Events** have the colour of the first choice field that isn't the one with the ring, which nobody sets, as a light fill with the name in it. One with a time has a bar at its left and the time first. A closed one is
  fainter. A press opens its page, a press on a day makes a row there, a drag moves it, keeping how long it is.
- **No date** lists the rows left out, to drag onto a day or to open. Without such rows it isn't there.
- **Month** has as many weeks as the month needs, and they fill the page. As many events as fit are shown, then "3 more", which goes to the day. On a phone events
  are thin bars, and below the weeks stand the rows of the day one pressed.
- **Week** and **day** open with 8:00 at the top, and today has a line for now. Events without a time are above the hours, five at most. On a phone a week is seven days under each
  other with their rows, since a seventh of its width is too little for a name. A day there has the week's days above it.
- **Year** is one table that fills the page without scrolling. A line for each month with its name at the left and a column for each day, 1 to 31. In each cell the weekday's two letters are small in the
  corner. Weekends are tinted, days that a month doesn't have are hatched, and today is outlined. Events are bars over their days, and "2+" says what didn't
  fit. On a phone it is turned: months across, days down, one letter, and a bar in the colour of the day's first event, doubled for more than two.
- **Years** has only the years, six in a line or three on a phone, without end in both directions, and this one filled.
- A press on a day, a month's name or a year goes into it, and it is seen to.

**The zoom.** A pinch, a touchpad's pinch, Ctrl with the wheel, and `+` and `-` go in and out.

- Going in, what is under the fingers grows until it is the page: the day, the week, the month's line or the year. Going out is the same run backwards, so what
  one was in ends up where it lies in the larger one.
- Both views are laid out once, as the zoom begins, and only moved, scaled and faded after that. With *r* the rect of the inner one within the outer one, as parts of the page, and *q* from 0 (all
  of the outer) to 1 (all of the inner), the inner one is *r.w^(1-q)* wide and *r.h^(1-q)* high. Its left is *r.x (1-w) / (1-r.w)*, its top alike, and the outer
  one is put where its *r* lies just there. Where *r* is as wide as the page (*r.w* is 1: a week in a month) the left is 0, and the top where it is as high. So both grow evenly, and neither ever shows past its edge. The inner one is seen from *q* 0.15 on and covers by 0.75; the outer
  one is gone at 1.
- *q* follows the fingers: a step is their distance times 2.2. Past a step the next begins in the same pinch, about the same day, so one pinch can go from the years to a day. Let go of,
  it settles in a fifth of a second: on, if past a third, else back. With the wheel, letting go is 170 ms without a turn.
- Where motion is off it changes at once, as the pinch has passed a third.
- **The menu, the five, the keys and a press go there in one animation**, however far it is: from the years to a day is a single zoom of a fifth of a second, from the one view to the
  other, never one step after another. *r* is then the rect of the day within its month's line, within the year, within the years, multiplied out, and the views between are neither
  laid out nor drawn. A press during it goes on from there to what was pressed last. Between two days or two months that don't lie within each other it is the cross fade a jump has everywhere.

Kept: `calendar_scale` in `DatabaseView`, one of the five, for who opens it next. Which day is shown is the tab's own.

### Chart

A sentence above it says what it is of, and its two words are menus: "**Cost** per **area**". The first is how many rows, or the sum of a number
field. The second decides the form, and there is no menu of forms:

- a choice or a check box: a bar for each, lying, in the choice's colour, its value written after it;
- a date: a standing bar for each month, 24 at most, the newest;
- a number: a point for each row, the first word up and the second across.

Fields of other types are not among the words. Axes end at 1, 2, 4 or 8 times a power of ten, in four steps. A bar pressed shows its rows beside the chart, where a row's page is,
each to be opened; on a phone they are a page with Back. That is the tab's own and nothing of the view changes. A point pressed opens its row. `scatter_x` and `scatter_y` go for `chart_of` and `chart_per`, and the kind `Scatter` for `Chart`.

### Table: the spreadsheet stays

A sheet on a canvas (projects/be3/plans/sheets_in_the_canvas.md) is for working something out: small tables beside each other, with text and charts between them. A table's own spreadsheet
view is for seeing and filling in every field of many rows, with the search, filters and order its board has, and on a phone. Both are the same grid
(`be-sdk-database-view`'s `grid::Grid`), with its keys, styles, formulas and totals. The cell bar is the app's own (`CellEditor` in `database_view/root/ui.rs`) and moves into that
crate, as a canvas's sheets need it too. What is then left of a view of its own is `spreadsheet.rs`, 32 lines now. What goes is its place in New, where Spreadsheet makes a canvas. It is called **Table** among a table's views, so that one word means one thing.

- A cell is always picked, the first one to begin with, so the cell bar always has something to say. The bar is the line under the frame. On a phone it is at the bottom, over the keyboard.
- Lines go on to the page's edges. The first blank line is a new row, and after the last heading stands `+`, which adds a field.
- Headings have the column's letter small before its name, and a menu: order by it, hide it, change the field.
- Choices are the chips they are elsewhere. Totals are a line that stays at the bottom, as sheets_in_the_canvas.md keeps them, step 2.

## A row's page

Beside the rows, 420 wide, in a wide window. On a phone it is the whole page, and Back returns to where the list was. Its line has the rows before
and after, its own tab, and a menu with Duplicate and Delete.

Then its name, large, as text; its values, one line each of a label and the value with no box, which becomes a field where it is pressed; the fields with nothing in them by name in one line, a press on which
begins it; and the text right below, with "Write something…". The text's block is made with the first letter, as `create_page` does now by a button.

## The fields

The same pane beside the rows, and a page on a phone. A line for each field: a grip to drag it by, its type's icon, its name and its type. A press opens it in place: name, type, choices, the switches its
type has, and Delete. One is open at a time. The last line adds one, which asks for its name and then its type. Below it is the prefix of the
row ids.

## Empty

- No rows: a list and a chart say what will be there and have New row. A board, a calendar and a table are shown as they are, with one line above: "Press
  a day to put the first row on it."
- Rows, but none left: "No row matches", why, and Show all rows, which takes away the search and the filters.

## What is stored

All of it in `DatabaseView`, which isn't frozen yet. Step 4 of projects/be3/plans/freezing_block_types.md freezes it, after these.

| Step | Comes | Goes |
|---|---|---|
| 3 | `shown`, a map from a column to a bool | `hidden`, `list_shows_empty_groups` |
| 8 | `calendar_scale`: day, week, month, year or years | |
| 10 | `chart_of`, `chart_per`; the kind `Chart` | `scatter_x`, `scatter_y`; the kind `Scatter` |

`totals` comes with formulas (projects/be3/plans/sheets_in_the_canvas.md, step 2), as an addition. Which view is picked, which day is seen and which bar is pressed are the tab's own.

## Steps

Each lands by itself, leaves the app whole, and has its paintings wide and on a phone, light and dark, with 0, 5 and 2,000 rows where that looks different, and on e-paper where colour says something. Each has tests by touch
and by keys of what it adds. Nothing in a step adds a setting that isn't named above.

### 1. Values and colours

Depends on: none.

"Values" above, in `be-sdk-ui-database`, used by the views there are, by the spreadsheet's cells and by a row's page. Tests: each way a date is written, across a year's
end; the next colour where some are taken and where all are.

### 2. The line

Depends on: none.

"The frame" without its panels: `header.rs`'s two headers become one line and its phone's form, and `ui.rs` shows the view picked. `TableView` is made for a view that isn't the editor's own block, over `RelatedContent`, as it
reads the table now. Display and the filters keep their contents and open from their icons.

Undo steps only the editor's own block (`beui_frame.rs`), so in a view that is a block of its own Ctrl+Z doesn't take back a change to a row even today. The
editor keeps a history (`Editor::keep_history`) of which block each change went to, the table or one of its views, and an undo steps the history of that one.

Tests: going between views keeps the tab, and where each is scrolled to; a view made, renamed and deleted from
its menu; an undo after going to another view takes back the last change, whichever view it was of; a view one may not edit is shown without its menu's changes.

### 3. What is left out, and the panels

Depends on: step 2.

The line of chips, the two panels, `shown` in place of `hidden`, the list without `list_shows_empty_groups`, and "Empty": the line above a board, calendar or table with no rows, and the
buttons that add a Status or a date. The prefix stays in the panel until step 5 moves it. projects/be3/decisions/a_table_is_one_block.md names `hidden`, and is corrected. `display.rs` and `filters.rs` shrink to them. Every kind shows by `shown` from here on. Tests: a field added later in a list and in a spreadsheet; a
row made under a filter has what it asks for; "No row matches"; a board and a calendar of a table without a choice or a date, and the field each button adds.

### 4. A row's page

Depends on: step 1.

`row.rs`. Tests: writing the first letter makes the page once and is not lost; an undo takes back the value typed; Back on a phone.

### 5. The fields

Depends on: none.

`database_schema/root/ui.rs`, with the prefix and what it says of others that have it, from `display.rs`. Tests: dragging a field by touch; Delete says how many rows have something in it.

### 6. List

Depends on: steps 1 and 3.

Tests: the columns that go as it narrows; typing three rows one after another; a row dragged to another group by touch. 2,000 rows open and scroll with no more work a
frame than now (projects/be3/plans/feels_fast.md has the figures).

### 7. Board

Depends on: steps 1 and 3.

Only the cards near what is seen are built, in each column. Tests: a card dropped on a folded column; the swipe settling on a column.

### 8. Calendar: its line, day, week and month

Depends on: steps 1 and 3.

Also `calendar_scale`, with all five cases, of which three are offered, and weeks that begin where the date picker's do. Tests: months of four, five and six weeks; "3 more" with an event that runs across; a row without a date dragged onto a day; the week on a phone.

### 9. Calendar: year, years and the zoom

Depends on: step 8.

The rect of a day, week, month or year within a view is asked of the view that drew it, so that the zoom knows nothing of how each is laid out. `PanZoom` in
`beui-components-unstyled` already tells a pinch and Ctrl with the wheel. Only the days seen are laid out. A recording of a pinch from the years to a day. Tests: where the zoom ends for a pinch let go of before and after a
third; one pinch over two steps keeps its day; motion off; from the years to a day by the menu in one animation as long as any other, with no view between built. A year of 2,000 events opens and pinches with no frame over the time a display gives it.

### 10. Chart

Depends on: step 3.

beui has `BarChart` and `ChartLegend` for bars that stand; lying ones and round steps are added there, and to beui-demo. Tests: each of the three forms; negative sums; the rows of a bar and Back from them on a phone; a table without a number; 2,000 points.

### 11. Table

Depends on: steps 1 and 3.

The cell bar moves to `be-sdk-database-view`, and what is new is that crate's, so a canvas's sheets get it too. Tests: typing in the blank line, `+`, the heading's menu, and the cell bar over a phone's keyboard.

### 12. New makes each kind

Depends on: steps 3, 6, 7, 8 and 10.

Spreadsheet, Calendar, Kanban, Database and Chart in New, where there is one Database now. Each makes one table whose own view is of that kind, with the fields it needs: a board a Status of To do, Doing and Done; a calendar a date; a chart
a choice and a number. Spreadsheet makes the table's Table until canvases hold sheets (projects/be3/plans/sheets_in_the_canvas.md, step 3), and a canvas with a sheet then.

## Done when

- Every kind shows something useful of a new table of 3 fields and of an old one of 15, with nothing set up, wide and on a phone.
- The first row is no more than one line from the top in a list, a board and a table, and two in a calendar and a chart.
- Nothing is cut off but names, which end in an ellipsis.
- The paintings of step 1 to 11 have been looked at side by side, and what every kind has stands at the same place in all.
