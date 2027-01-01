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

1. **The pages** that aren't new: a repository's (version control), the table, chat, the map, calendars, the terminal's and
   the canvas's bars. Each in light, dark and on e-paper, wide and on a phone; cards, tiles and empty places with the
   kind's icon in an `IconTile`.
