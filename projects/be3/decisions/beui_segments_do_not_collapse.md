# Styled has segments and no tabs, and they do not collapse when their row does not fit

`styled::SegmentedControl` is the one row of short options, whether they are values (calendar's
Day/Week/Month, be-host's invite role) or views (the narrow date picker's Date/Time, the key
picker's ways to find a key), with radio semantics for both. It stays what it is at any width: its
segments share the width and ellipsize their labels. More views than fit in segments are rows that
open pages, as in Settings on a phone. The dock's document tabs are the dock's own, on
`unstyled::Choice`.

## Why

A control that changes kind with its width moves the person's target and changes how it is
used (one click becomes two, arrow keys become a popup) for no reason they can see, and every
use of it has two looks to test. Tabs beside segments were two looks for one thing: apps used them
in two places, for two or three short options each.

## Rejected

- Collapsing into a `Select` when the row doesn't fit (`Collapsing` over `unstyled::FirstFit`),
  which beui did before: see Why.
- A fixed breakpoint for collapsing: it would collapse rows in narrow panels with room to spare.
- A styled `Tabs` whose row scrolls when it doesn't fit: it needs its own way to keep the chosen one
  in view and to show there is more, for rows too long to be good tabs.
