# beui insets: padding a child may reach into

A container's padding becomes insets it offers its children. A child that doesn't take them is
placed inside them, exactly as padding places it today. A `Frame` with `takes_insets` fills the
rectangle the insets were cut from, on the sides it names, and is told how much it reached
into, so it can keep its own content clear. What it holds knows nothing of it:

```rust
<Frame padding=…>                       // offers its padding as insets
  <Text>"some content"</Text>
  <Heading>"heading"</Heading>
  <Frame takes_insets=InsetSides::HORIZONTAL><Image /></Frame>   // flush with both edges
  <Text>"more content"</Text>
</Frame>
```

That is built, on both cores (projects/be3/guides/beui/core.md, Insets). What is left is who uses it: scrolls,
rows and the window.

## Why

Padded content with one piece that goes edge to edge (a picture in an article, a scroll in a card,
a row whose highlight reaches the sides while its text lines up with the padding) has two answers
today, in beui and in CSS. Both make the wrong party know the number:

- **Undo the padding with a negative margin.** In beui this is `unstyled::Scroll`'s `bleed`: it
  wraps itself in `<Frame padding={-bleed}>` and pads its content back
  (`beui-components-unstyled/src/scroll.rs`). Styled spells the parent's padding for it:
  `Bleed::CARD`, `Bleed::DIALOG`, `Bleed::POPOVER`, per-side switches like
  `Bleed::DIALOG.top(false)`, and `Bleed::dialog(titled, footed)`. Its users:
  - styled's Dialog body, Tree and TileGrid;
  - the desktop's Wi-Fi popover and popup;
  - the workspace's rename dialog and block picker;
  - be-sdk-shell's pick list;
  - a beui-demo sample.

  The child repeats its container's number, and the two drift apart when either changes.
- **Split the container** into a padded part, the edge-to-edge piece and another padded part.
  One piece of content becomes three, and spacing and grouping move to the wrong places.

The rule in projects/be3/guides/beui/components.md ("padding goes inside a scroll… a scroll that is part of
a padded surface takes `bleed` instead") exists because agents kept getting this wrong. So does
the beui-demo test `tabbing_through_every_page_shows_each_focus_ring_whole`, whose message points
at `bleed`. With insets, a `Scroll` in a card that takes its insets gives
`scroll(padding(content))` without anyone writing it.

The same model covers the window's own insets. The runner hands the program only the safe rect
(`beui_core::program::safe_rect`, `beui-runner/src/lib.rs`), and the soft keyboard's inset
joins the safe area (projects/be3/guides/beui/platforms.md). Offered as insets instead, the system bars and
the keyboard let a page's scroll run under them, edge to edge, with its content padded clear of
them.

## What takes them

- a scroll pads its content by what it takes and keeps its bar clear of it;
- a row pads its text by it while its highlight fills the width;
- where a component always wants the insets (styled `Scroll` inside a surface), it takes them
  itself, so apps write nothing.

**A scroll with nothing to take** (one below a dialog's title, which `Bleed::dialog` reaches
into the list spacing for today) gets room for focus rings at that edge from styled `Scroll`'s
own ring-width token, not from insets.

On the HTML core the root offers `env(safe-area-inset-*)` and the keyboard's inset the same way.

## Done means

- `bleed` is gone from `unstyled::Scroll`, and `Bleed` from styled. Dialog, the tree and tile
  faces (the collection faces once projects/be3/plans/beui_collections.md lands) and the app sites (the
  desktop's Wi-Fi popover and popup, the workspace's picker and rename dialog, be-sdk-shell's
  pick list, beui-demo) take insets instead. The focus-ring test
  `tabbing_through_every_page_shows_each_focus_ring_whole` passes, with the message it fails
  with (`beui-platform-headless/src/testing.rs`) pointing at insets.
- The root offers each window's safe area and keyboard inset as insets instead of shrinking the
  program to the safe rect. A page that doesn't take them looks as it does today. A styled page
  scroll takes them, so its content scrolls under translucent system bars on Android and stays
  clear of them at rest.
- `projects/be3/guides/beui/components.md`'s scrolling
  rule ("padding goes inside a scroll… takes `bleed` instead") is replaced by a pointer to them.

## Steps

3. **Scrolls.** Styled `Scroll` takes the insets of the surface it is in. `bleed` and `Bleed` go,
   and every site moves. Touches `beui-components-unstyled/src/scroll.rs`, styled's scroll and
   dialog, the app sites. Depends on: projects/be3/plans/beui_unstyled_parts.md step 1 (Scroll as
   parts), which rewrites the same `scroll.rs` and lands first.
4. **Rows.** Menu rows, list rows and tree rows take horizontal insets for their highlights,
   replacing any padding they repeat from their panel. Depends on: step 3.
5. **The window's insets.** The root offers each window's safe area and the keyboard's inset as
   insets; page scrolls take them. Both providers do: beui-runner (`safe_rect` in
   `beui-runner/src/lib.rs` goes), and the window interface the host serves the root guest
   (projects/be3/plans/host_as_platform_adapter.md, step 23), whose window reports carry the safe area and keyboard
   inset for the root to offer. Depends on: step 3.
