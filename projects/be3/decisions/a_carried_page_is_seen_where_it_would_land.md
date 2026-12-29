# A carried page is seen where it would land

While a tab is carried, the dock shows the state after the drop everywhere: the carried page is in the
opening, or in the floating window the drop would make, and the pane it leaves shows what it will
show then. The page keeps the size it has, clipped over its background, and is laid out for its new
size once, by the drop. A page uncovered meanwhile has the size of the one that was over it. Only
tool bars are laid out for each place, as they lie along its edges. An outline marks the place, with
no tint over the page. A tab never opened shows its icon and name, as no app starts while one is
carried.

## Why

An empty, tinted opening says where a page lands but not what the result looks like, and the page
stayed in the pane it was about to leave, so neither half of the picture was the one the drop makes.

The page is moved, not built again: it is the same `Kept` node, so its scroll goes along and there is
one way of placing pages. It loses the keyboard on the way, which it is given back once it is put
down. What is around it is built anew at each place: of a tab with panes, the rows of tabs start
unscrolled. Keeping its size means no app lays out its page while places are tried, so trying them
stays smooth however slow the app is. An outline also reads on e-paper, where a tint
does not.

`beui_drags_are_reachable_places.md` rejects building the states a drag could reach. This builds none:
it moves pages that are built, and one that is not shows its icon and name.

## Rejected

- **An empty, tinted opening:** what this replaces.
- **Laying the page out at the size of each place:** every app would lay out at every place passed.
- **A picture of the page:** a second way to show a page, needed only if moving it cost the app a frame
  or its scroll, which it does not.
