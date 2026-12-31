# The look

Goal: beui's styled components, and every page made of them, look like one careful design: real font weights, rounder
corners, quiet fills instead of lines, clear headings. Glass and its edges stay as they are
([glass.md](glass.md)); so do e-paper's solid black and white, the absence of shadows, one control height of 40, and
the person's own text size.

The values are beui's tokens: `Weight`, `Radius`, `TextSize`, `Space` and the themes
([components.md](../guides/beui/components.md), [text.md](../guides/beui/text.md)). What is left is components that use
them as the design does. No page sets a colour, a radius or a size of its own.

Names and buttons are medium, headings and what is chosen semibold, large titles bold.

## Steps

1. **The components**, each beside its picture in the demo: buttons (primary filled, others quiet), fields (filled,
   without a line), segments, rows of lists and trees, headings of sections, cards and tiles with a kind's icon in a
   square tinted in its colour, menus, panels and sheets, dialogs, tabs (a line above the one shown), empty places,
   notices.
2. **The pages** that aren't new: Settings, history, sharing, the table, chat, the map, calendars, the terminal's and the
   canvas's bars. Each in light, dark and on e-paper, wide and on a phone. *Depends on:* 1.
