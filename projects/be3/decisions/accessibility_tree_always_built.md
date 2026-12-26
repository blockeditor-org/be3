# beui builds the accessibility tree whether or not a screen reader asks for it

beui keeps the accessibility tree built all the time, instead of only while an assistive
technology is reading it. What changes in it is passed on, from the app to the root and from the
root to the host, as the change that made it: each step takes the nodes that changed and works out
what follows for those that name, hold or move with them, so an update costs the nodes that changed
and their lists of children, and not what the tree holds.

## Why

It is wanted often, so the way to make it cost less is to make building it cheaper. Many programs
read the tree beside screen readers, and none of them may make an app noticeably slower.

## Rejected

- Building the accessibility tree only while a screen reader asks for it: switching it off
  saved about 4%.
- A switch by which the host asks each app for its tree, and each app its views, once a program
  reads it: an app, a root and the host each held a tree that was there or not, cleared and made
  again whole as the switch went, and what a program met first was a rebuild of everything open.
- Finding what to pass on by comparing the whole tree with the one sent before, or sending the
  whole tree again because a part of it moved to another view: in a long list, one row added cost
  every row.
