# A terminal beui

Depends on: plans/beui_input_in_unstyled.md (recognisers in unstyled), plans/beui_unstyled_parts.md
(unstyled takes no look), and plans/beui_core_split.md's single rich layout API (TextArea lays
text out through the core).

Set aside: nobody plans to ship it. It is the test of whether unstyled is clean: a terminal beui
reuses beui's core and all of unstyled, and writes only a styled layer of its own. 1 layout unit
is 1 cell.

## The shape

Not a third core. The native core already lays out, hit-tests, focuses and stacks layers without
knowing its renderer, platform or fonts, so a terminal is three new pieces under it and one
beside styled:

- **`beui-platform-terminal`**, a `beui_runner::Platform`:
  - raw mode and the alternate screen;
  - keys, through the kitty keyboard protocol where the terminal has it and legacy sequences
    otherwise;
  - SGR mouse reports (mode 1006, with 1003 for hover) as pointer events in cell coordinates;
  - the wheel in lines, focus in and out, bracketed paste, `SIGWINCH` as a resize;
  - the clipboard through OSC 52;
  - one window, sized in cells, at `pixels_per_point` 1.
- **`beui-renderer-cells`**, a `beui_runner::Renderer`. It turns a `WindowOutput`'s shapes into a
  grid of cells: fills become background colours, galleys become characters with their colour
  and weight, strokes along cell edges become box-drawing characters. It writes only the cells
  in the frame's `damage`, as a diff of escape sequences, in truecolor or the nearest 256-colour
  palette entry.
- **A cell `FontBackend`.** Every glyph is 1 cell tall and as wide as its Unicode width (1 or 2).
  The size a style asks for is ignored: a heading is bold or coloured, never taller. Every
  galley lands on whole cells.
- **`beui-components-styled-tui`**, a styled layer composed from unstyled parts:
  - `Space` resolves to 0 or 1;
  - a border takes a cell and draws box characters;
  - a focused control is shown in reverse video;
  - a caret is the terminal's own cursor, placed where `Interactive`'s input-method cursor
    rectangle says;
  - motion is skipped, which works because motion is the styled layer's choice
    (decisions/beui_unstyled_is_styled_by_composing_parts.md).

## What has to change in unstyled

**Pixel distances.** Most of unstyled's constants are already free of units: fractions,
ratios, times. The distances in pixels are wrong at 1 px = 1 cell:
- `TOUCH_DRAG_THRESHOLD`, `DRAG_THRESHOLD`, `MULTI_CLICK_DISTANCE` (`beui-types/src/input.rs`);
- `AUTOSCROLL_DEAD_ZONE` (`gestures.rs`);
- `TOUCH_HANDLE_HIT_RADIUS` and `CARET_HANDLE_TAP_SLACK` (`text_area.rs`);
- `Scroll`'s 40 px `STEP` and pan-zoom's `KEY_STEP`.

They become values a platform can set, alongside the window's scale. A terminal sets slop to 0
cells, multi-click distance to 0 and a scroll step of 1 line; every other platform keeps today's
values through its scale factor.

**Text.** The text area's em ratios (`MARKER_COLUMN_EM` and the rest in `text_area/hooks.rs`)
become whole columns, through the fields
plans/beui_unstyled_parts.md turns them into.

**Keys.** Anything that waits for a key release gets it right after the press, since a legacy
terminal sends no releases.

## What doesn't port

`Drawing`, `Canvas` and `PanZoom` (`beui::canvas`) draw vectors. The cell renderer fills a
drawing's bounds with its average colour, or with braille dots for strokes; apps that live on a
canvas stay graphical. Pictures need sixel or the kitty graphics protocol, or show their
alternative text. There is no touch, so finger claims don't apply. The accessibility tree is
unused, since terminal screen readers read the screen.

## Steps

1. **The platform, the renderer and the cell font,** with styled unchanged. How far the existing
   styled layer gets at 1 unit = 1 cell shows which unstyled constants and styled faces assume
   pixels.
2. **The unstyled changes above.**
3. **beui-components-styled-tui behind the same `beui::styled` API,** picked by a `--cfg` the way
   `beui_html` picks a core.
4. **beui-demo, the checklist and the text editor** running in a terminal; the shared beui-tests
   scripts passing on the terminal platform for keyboard, mouse, menus, dialogs and text editing.
