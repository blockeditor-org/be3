# beui collections: one model, interchangeable arrangements

Depends on: none.

A collection's selection, renaming, menus, pastes and dragging are `Collection`'s, whichever
arrangement is in it, as projects/be3/guides/beui/overlays.md ("Collections") describes. What is
left is the lists that pick one of their rows and are not collections yet, and selecting several
without a mouse or a keyboard. More arrangements are in
projects/be3/plans/deferred/beui_collections.md.

## Steps

6. **The presentation's filmstrip.** Its slides are picked one at a time and reordered, with one
   shown.
7. **The settings' sections.** Their links (projects/be3/crates/be-app-settings/src/root/ui.rs) pick
   the one page shown. Some are disabled, which `CollectionItem` does not say yet.
8. **A game's moves.** The table of moves (`be-app-deterministic-game`'s moves.rs) shows the one the
   board is at, with every move a Tab stop.
9. **Selecting several by touch.** Ctrl, Shift and dragging need a mouse or a keyboard.
