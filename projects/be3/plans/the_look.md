# The look

Goal: beui's styled components, and every page made of them, look like one careful design: real font weights, rounder
corners, quiet fills instead of lines, clear headings. Glass and its edges stay as they are
([glass.md](glass.md)); so do e-paper's solid black and white, the absence of shadows, one control height of 40, and
the person's own text size.

What it takes is values in one place, and then components that use them. No page sets a colour, a radius or a size of
its own.

## The values

- **Weights.** Text is regular (400), medium (500: names, buttons), semibold (600: headings, what is chosen) or bold
  (700: large titles). They are the font's own. Today the app has Inter's regular alone and thickens it.
- **Corners.** 6 for what is inside a control, 8 for rows, 10 for buttons and fields, 12 for groups of
  controls and tiles, 14 for cards, 16 for panels and dialogs. What lies within something round has its radius less the
  distance between them.
- **Text**, at the usual size of 14: 12 for counts and shortcuts, 13 for second lines and section heads, 14 for
  text, 16 for a card's name, 18 for a panel's title, 26 for a page's. Second lines are 1.35 high, names 1.25.
- **Colours**, where they differ from today's: muted text is 9aa6ba (dark) and 566074 (light), a primary button is
  filled with 3a6ad4 (dark), and the edge of what floats or can be picked is 4a5770 (dark) and 96a0b2 (light).
- **Spacing.** 4, 6, 8, 12, 16, 20, 32: 12 between things of a kind, 20 between sections, 32 around a wide page.

## Steps

1. **The values.** The font's weights, `Weight` with four cases, the radii, sizes and colours above.
2. **The components**, each beside its picture in the demo: buttons (primary filled, others quiet), fields (filled,
   without a line), segments, rows of lists and trees, headings of sections, cards and tiles with a kind's icon in a
   square tinted in its colour, menus, panels and sheets, dialogs, tabs (a line above the one shown), empty places,
   notices. *Depends on:* 1.
3. **The pages** that aren't new: Settings, history, sharing, the table, chat, the map, calendars, the terminal's and the
   canvas's bars. Each in light, dark and on e-paper, wide and on a phone. *Depends on:* 2.
