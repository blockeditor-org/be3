# Tabs and segmented controls do not collapse when their row does not fit

`Tabs` and `styled::SegmentedControl` stay what they are at any width. Tabs that don't fit
scroll along their row, as a horizontal `Scroll`, and keep the chosen tab in view. A segmented
control shares the width among its segments and ellipsizes their labels. Neither turns into a
`Select`. A segmented control stays a separate component over `Choice`'s `Radio` kind: tabs
switch a panel, a segmented control picks a value (calendar's Day/Week/Month, be-launcher's
Open/Closed, be-host's invite role), with radio semantics.

## Why

A control that changes kind with its width moves the person's target and changes how it is
used (one click becomes two, arrow keys become a popup) for no reason they can see, and every
use of it has two looks to test. Scrolling and ellipsizing are what the components can do
simply, and match how tabs and segments behave elsewhere.

## Rejected

- Collapsing into a `Select` when the row doesn't fit (`Collapsing` over `unstyled::FirstFit`),
  which beui did before: see Why.
- A fixed breakpoint for collapsing: it would collapse tabs in narrow panels with room to spare.
