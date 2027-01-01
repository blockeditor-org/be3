# The look

Goal: beui's styled components, and every page made of them, look like one careful design: real font weights, rounder
corners, quiet fills instead of lines, clear headings. Glass and its edges stay as they are
([glass.md](glass.md)); so do e-paper's solid black and white, the absence of shadows, one control height of 40, and
the person's own text size.

The values are beui's tokens: `Weight`, `Radius`, `TextSize`, `Space` and the themes
([components.md](../guides/beui/components.md), [text.md](../guides/beui/text.md)). What is left is pages that use
them as the design does. No page sets a colour, a radius or a size of its own.

Names and buttons are medium, headings semibold, large titles bold. What is chosen shows by its fill, not its weight, so
that nothing moves as it is chosen.

## Steps

1. **The pages** that aren't new: a repository's (version control) and the table. Each in light, dark and on e-paper, wide
   and on a phone; cards, tiles and empty places with the kind's icon in an `IconTile` (`KindTile` of be-sdk-beui as
   the `tile` of an `EmptyState`).
2. **What is left of the apps' pages**: chat's attached blocks, which are plain links on a message; the video's clips,
   which are outlined; and the calendar's week, which is ruled by lines.
