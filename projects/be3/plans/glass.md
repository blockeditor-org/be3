# Glass

**Where it stands.** Steps 4 to 6, the rest of a phone, are next. The stacked bar floats over a phone's page as glass already, and
the page behind it is told its insets (projects/be3/guides/beui/docking.md, Modes); "How a phone is laid out" is what is
still to come.

What is known and left so: Space draws with a `Glazier` of its own, since only one listener hears when glass is newly ready;
and the shade over the page beneath one that is moved aside (`back_shade`), which the dock draws itself, is not seen through a phone's bar. A chosen tool of which a scrolled bar shows less than its
end is round has corners as small as what shows of it, so its glass goes a little past the bar's curve: be-lib-glass's pieces
have a rounded rect each, and one cut by its slab's would need both at every step of a ray.

Windows, title bars, tabs, tool bars and popups can be slabs of refracting glass, after
github.com/pfgithub/glassui: what lies behind bends through their edges, blurs behind frosted parts and
shifts as a window moves. It is for every host that draws with wgpu: the desktop
(`be-host --desktop`), the ordinary app window, phones, and Space last. On the web, and wherever it is
turned off, the same components paint solid colours.

The root's dock is glass already: its windows, title bars, tabs and menus, on the desktop and in the app window, and a phone's bar.
So are the menus, popovers, sheets and dialogs of every app and, over a phone's page, the bars of the apps' docks that are joined to it
(projects/be3/guides/apps/runtime.md, The layer list; `Material` and `Pane` in projects/be3/guides/beui/components.md;
projects/be3/decisions/the_host_draws_the_glass_under_a_view_which_only_says_where_it_is.md). What is left is cards,
what lies on a panel, the apps' bars in wide windows, a wallpaper to see through it, the desktop's bars, the rest of a phone, and Space.

**A view reports its glass panes, and what composites the view draws them under its surface.** Text and
content stay pixels on a surface that is transparent where the panes are. Only the host holds
every window's pixels, so only it can refract them.

## The mock-up

The look was settled in browser mock-ups over several rounds with the user, and be-lib-glass's shader is ported from
theirs, but for glass that lies close and content seen from behind. They are
https://claude.ai/artifact/QzP6cdNDW273TFK8J8MbNa ("Glass desktop mock-up", whose "As the app" button fills the
screen with one of its windows) and https://claude.ai/artifact/Mggpz6zHk3wtfErPWFH1BM ("Glass phone mock-up"). They
are private to the user, so they open only for a session on their account. Nothing below needs them. The phone's
tilt, which leans the eye with the device, is not part of this plan.

## Rules

- **Two looks, no third.** Glass, or solid. A flat imitation (tint, blur and drawn side walls) was
  tried and set aside as not good enough. So were windows of paper, card, brushed and smooth metal and glazed
  ceramic: glass was the clear choice, and what was worth keeping of the metal, light on its polished edges, is
  part of the glass.
- **Glass casts no shadows.** Shadows between windows were tried and did not add enough. Edges tell layers apart.
- **Glass takes the colour of what is behind it.** Nothing is laid over what shows through; only its brightness is held to
  where text can be read, so a picture scrolling under a bar shows its colours, and black stays black.
- **One design of the chrome.** A window on the desktop, a Space panel, the ordinary app window and a phone's are made of
  the same faces and the same code, a tab with tabs of its own too: a phone's dock is laid out differently, stacked, and
  looks no different. Nothing is laid out differently to show glass off.
- **The glass depends on where the window is.** On a screen, one eye sits in front of the middle of
  each display, so a window's edges bend differently as it moves. A look that ignores the
  position loses the effect.
- **A slab shows its sides.** The eye sees the sides that face the middle of the window, past the slab's face: 4 points at the end of
  a phone, 7 at the side of a display. They are what makes glass a thing with a thickness, and were cut off at the face's
  outline once, which the user missed at once. What is drawn, copied, damaged and redrawn on a move has room for them (`Eye::sees`);
  layout, insets, radii and presses know nothing of them.
- **In Space it is real 3D,** drawn from each eye for whatever angle it is seen from, never a
  picture made for one viewpoint and put on a panel.
- **What is written on glass can be read over any page:** at least 4.5 : 1, and an icon with a colour of its own seen, at least 3.0 : 1. A material's stain bounds how light or dark the
  glass gets, and its text is drawn in a colour that holds against that (`held`), the same with glass on or off.
- **Frosted glass is frosted on every face.** What is behind shows as softly through its edges and sides as through its face, in every
  theme. Only the light along its edge is sharp.
- **Content is never on curved glass.** It is clipped where the flat face ends and the bevel
  begins, which gives a small inset by itself. There is no fixed inset, and content shows its exact
  colours, with no reflection over them (OLED black stays black).
- **Components don't ask.** Nothing above the base primitive checks whether glass is on. The setting only changes how
  a surface is painted, glass or an opaque fill with a border: every rect, inset and radius is the same either way, on
  hosts that offer none too.

## The design

### What the materials lack

- In a light theme the absorption is at 0.6 of its full strength (`TINT_IN_LIGHT`), since the full one makes a face greyer than a plain
  page. What tells such glass from its page is a cool blue (`COOL`), as a face cannot be much brighter than a page
  that is nearly white, and, where it hangs over the page, an outline (`OUTLINE`). A window's frame has none: it would be a border. Over a picture the absorption is to be the full 1.34 with no outline: the materials hold both, and the
  window says whether there is a picture behind.
- A field, tile or button lying on a `Panel` is to be filled with `ColorRole::OnPanel`, which is see-through so the
  colour behind the panel reaches it too: white at 8% in dark themes and 42% in light ones, hovered 17% and 63%, and the
  ordinary control colour in E-paper. It is the same with glass on or off.
- `Card` is still a plain `Frame`. It chooses a `Material` in step 10.

### The desktop's bars and popovers

In points, in every theme and with glass on or off:

- The desktop's three bars (projects/be3/guides/desktop/shell.md, The bars) stay three movable dock bars. The
  band they share is 38 high and 8 from the display's edges, with outer corners of radius 10, and reads as one slab:
  `Chrome` tiles (the focused window's chip and an open popup's button `Active`, a hidden window's `Faint`) with
  `Bar` between, 0.5 apart.
- What opens from them is one `Panel` each (`PanelFace`).

### How a phone is laid out

The stacked dock (`DockMode::Stacked`), in points, in every theme and with glass on or off. The page has the
whole window, and the stacked bar floats over it at the top. Still to come:

- On the files, the bar's middle holds the files' own controls in place of a name: the filter, then Add and the
  account. So there is one bar, not the stacked bar with the files' tool bar under it. The file
  tree declares them as a `DockBar` in a `Docking` of its own, marked `in_title`: the stacked bar shows such a bar in place
  of the icon, name and actions, and a tiled pane shows it as a band along its top, as the `Toolbar` is
  now. Its second row (Up and the path, `Location`) becomes the first row of the page and scrolls with it.
- A chat's message box becomes a `DockBar` along the bottom, which floats as a tab's other bars do.
- An editor's gathered side panels stay one foldable panel below its stage: a plate with its row of tabs, parted
  from the stage by a seam, as a tiled panel is.
- The compact dock and the tiled dock on a wide phone or tablet are laid out as a tiled window.

### Which of an app's views are glass

The root offers glass where a view is a layer of its own over others: a joined dock's bar and all that is anchored
(projects/be3/guides/apps/runtime.md, The layer list). There every pane is glass, as in the root's dock. A page is offered none, since a
pane cuts a hole in whatever its surface drew beneath it: a bar over content its own app draws, or a menu that stays within its
window, would show what is under the window in place of the page. So the bars of an editor placed in another's page, whose dock
joins none, stay solid.

### Bars in wide windows

From the code; none of it has been run.

- **They have a view of their own already.** The root asks for every bar of a joined dock as a view, clear but for what the app draws on it,
  and offers it glass (`bar_effects`, for a session's dock and for an app's within it) whatever `DockMode` the dock is in. So a bar floated
  over an edge, in a band beside its page or popped out goes through the very offer a phone's bar does, and **the protocol
  needs nothing**. They are solid only because `DockBarSurface` takes a `Material` where its dock is stacked
  (`DockBarControl::over_stacked`) and is a plain `Frame` elsewhere.
- **Floated or popped out,** a bar is what a phone's is: `Chrome` pieces cut to round ends, hanging over its page (`provide_over_page`), in the
  heights and paddings of `Place::Slab`. Its size changes with that, with glass off too.
- **In a band** the root's document fills the band (`DockBarBandFace`, `BAND_FILL`) under the bars' views. A bar of glass over a band of
  glass would be glass on glass, so the band holds none: it is a `Material::Seam`, whose fill shows only where there is no
  glass, and each bar in it is a square-ended slab, `Chrome` tools with `Bar` for the rest, that fills its length of the band.
- **A hidden bar the desktop reveals** is such a band in a layer of the root's over the pages, so its bars are views over them like any other.
  The desktop's own faces come with step 2.
- **What each costs.** No surface more: the bars are drawn on their own today. One slab more, so the root's list has a layer more for
  each bar. A bar costs the glass nothing while nothing moves under it or in it. While the page scrolls under it, it costs by its pixels: a phone's second bar,
  1,170 by 140 of them, took 35 to 65 ms of lavapipe a frame, so one of 430 by 48 points at 2 should take about half that. A band beside its page has only
  what lies behind the window under it, which moves with the window alone. The pictures glass needs are the window's, whatever number of bars it has.
- **An editor placed in another's page** draws its bars in the page's surface, and there the offer does not reach. To have a
  view, its bar would be asked for as a joined dock's is, but cut to its card, under what its placer puts over that and moved with the
  placer's camera, for every such editor on a canvas: a surface each and new rules for where it lies. Not worth it: a bar shows only
  on the editor being edited, which can be opened in a tab.

### Glass inside a page

Where glass may be, so that it goes no further: bars, tabs, menus and sheets, which float over a page, and a card that groups
things on one. What lies in a card (its controls, rows and text) is solid, no glass lies on glass, and a page's own text
and its lists of files are never glass.

- **What lies behind.** Mostly the page's own plain colour, so there is nothing to see through such a card and frost shows only that colour. Its
  look is all in its edges: the bevel with the lamps on it, the sides that face the middle, and those changing as the page scrolls
  past the eye. So a card needs a stain that parts it from the page, as `Panel` has.
- **Which cards.** A card on a plain page is a `Frame` in the document's bottom layer with nothing of its own surface under it, so
  its page can be offered glass for it alone. A card in a card is solid, and so is a card over a picture its own page draws.
- **What it may cost.** A page of 30 cards scrolling redraws all of them each frame. The bound the step must hold: with 30 cards in sight
  at a phone's 390 by 844 at 3 the frame takes at most 1.5 times what it takes with them solid, and a card nothing moved in costs nothing. A card over a plain
  colour can be drawn without a copy or frost: only its rim of bevel and side is traced, and the rest filled.
- **What lies in it.** Tracks, fields and lines are filled with colours made for a solid card, and some are the very colour of a dark
  glass one. They need `OnPanel` (What the materials lack).
- **Only the paint changes.** The same rects and radii with glass off.

be-lib-glass must also run in a wasm guest on be3:gpu, since Space will be one.

### Wallpaper

On the desktop, glass over a plain colour shows little. The app window and the phone have no wallpaper. The desktop's is an image block, which a display setting names
(`DisplaySettings`, so it is chosen for every device or for one, as the theme is). It is picked with the
block picker, and an image file imported there becomes a block as anywhere else.

The desktop app shows the block as a child: passive, without a frame, taking no presses, its place
covering the display at the proportions the child says it wants, cut off at the display's edges. So
the image app decodes and draws it, and neither the desktop app nor be-root reads an image block. It
is placed as a live child, not `ChildMode::Preview`, whose picture its placer draws in its own
surface. Each further display's view places its own.

It cannot lie where children do. A view's glass is under its children, so the wallpaper would cover
the bar's glass. `ChildLayer` gets a third value, `Behind`: under its placer's glass, and under
every child that is `Below`. The placer cuts no hole for it, but clears to nothing, so it shows wherever the
placer draws nothing. The order of a view is then: children behind, glass, children below, the
view, children above.

While there is no wallpaper, or its block is deleted, can't be read or has not loaded, the desktop shows the
theme's `Background`, as today.

### What it costs

The CPU time of lavapipe's threads a frame, off and on, each frame asked for as a shot. Automatic draws no glass on such a
GPU; what they say is how much more there is to draw.

| | off | on |
|---|---|---|
| a page scrolled under a phone's bar (390 by 844 at 3) | 330 ms | 570 ms |
| a page scrolled at 4K (1920 by 1080 at 2) | 778 ms | 1,080 ms |
| a tab's menu opened or closed at 4K | 70 ms | 485 ms |
| a small window dragged at 4K | 91 ms | 890 ms |

A phone's sheet and bar of glass and the same solid (`app-glass`, the time of 40 steps of a finger):

| | off | on |
|---|---|---|
| its list scrolled | 480 ms | 420 ms |
| itself moved between its stops | 660 ms | 1,830 ms |
| a page going back under the phone's bar | 460 ms | 770 ms |

What lies under the topmost glass is kept (`Kept` in `src/root/window/glass.rs`), without which the sheet's two were 3.7 and 3.5 times
the solid sheet's. Nearly all that is left of the moved sheet is its glass, which looks different in each frame.

The glass of a second bar costs far less than the first's: a page scrolled under a phone's bar and its own bar of tools takes 390 ms
with glass off, 640 with the phone's bar of glass and 670 to 710 with both.

Its pictures take 31 MB on the phone and 85 MB at 4K, and nothing where glass is off. What keeps it to that:

- Only what changed is drawn anew (`changed_area`), also where a window, a popup or a slab comes or goes.
- A pixel of frost whose samples all land on one plane reads them at once, from a quarter-size picture that holds them
  (`softFragment`). Only near a window's edge under the glass does it follow 12 rays.
- Each part of a slab is drawn with the panes near it alone, so a row of 40 tabs costs little more than one of four.

### What went wrong in the mock-up

- Drawing every window again on each move was too slow, and so was drawing whole windows: keep one
  picture of the lowest unchanged ones, and copy, blur and draw only inside the damage.
- Waiting for the GPU to finish before starting the next frame made drags stutter although each frame
  took under 5 ms. Pace by the display.
- A reflection over content turned OLED black grey, so content has none, nor has any flat face there.
- A film of colour laid over what is behind made frost look like paint: pictures under it lost their colours. A stain
  replaced it.
- `smoothstep` with its bounds the wrong way round is undefined in WGSL. Write `1.0 - smoothstep(low, high, x)`.
- A bar's label mirrored in its own edges looked like a ghost of the text over a plain colour. Drawing the
  surface over the slab, as this plan does, leaves it out.
- The app window was first drawn as bars floating over full-height panels. It was a third design to maintain, and was
  dropped for the desktop's window.
- Content over a bevel looks wrong, and so did a fixed 1 px inset made to avoid it.

## Steps

1. **What lies on a panel.** `ColorRole::OnPanel` (What the materials lack), chosen by what is on a `Panel` itself and not by each
   place it is used, with `held` and `provide_on_glass` gone where it takes their place. Done when: paintings of a popover of fields,
   tiles and buttons, one of them dangerous, in every theme, the same with glass on or off but for the glass. Depends on: none. Crates:
   beui-types, beui-components-styled.
2. **The desktop's bars.** Laid out as above and made of materials. Done when: paintings of the desktop with its bars in
   every theme. Depends on: none. Crates: be-app-desktop, beui-dock, beui-dock-host.
3. **Wallpaper.** `ChildLayer::Behind`, the display setting naming an image block with its row in the
   settings editor, and the desktop app placing it on each display. Done when: a test in be-sdk-root lists a
   child behind before its placer's other children and before its glass;
   paintings of the desktop with a wallpaper, on one display and on two of different shapes, and with the
   setting naming a block that is gone. projects/be3/guides/apps/children.md describes `Behind`. Depends on: none; it looks right
   without glass too. Crates: be-sdk-api, be-sdk-beui, be-sdk-root, be-app-desktop, be-block, be-app-settings.
4. **The files' controls in a phone's bar.** `in_title` bars, still solid, and the files' controls as one, as laid out above.
   Done when: paintings of the files in every theme. projects/be3/guides/apps/editor.md
   (Phones) and projects/be3/guides/beui/docking.md (Modes) describe it. Depends on: none.
   Crates: be-sdk-api, be-sdk-beui-dock, beui-dock-host, beui-dock, be-app-workspace, beui-dock-state, be-app-file-tree.
5. **The chat's message box.** The chat's message box as a `DockBar`. Done when: paintings of a chat at a phone's size and of a
   sheet over it. Depends on: none. Crates: be-sdk-root, be-app-chat.
6. **Sheets and dialogs.** Both are a `Panel` now (projects/be3/guides/beui/components.md, Sheets). Still to do: the
   user looks at pictures of both in every theme; a host test at a
   phone's size finds the format bar's panes over the page and a sheet's over both; lavapipe images of a page scrolled under both bars and
   under a sheet in the light, dark and OLED themes; and the Android build compiles with it. Record here, from lavapipe, a frame of a sheet
   raised over a page and of what it holds scrolled, against the same with glass off. What lies on them (fields, tiles, chosen rows) gets its colours in step 1. A dock's dialogs with a title bar
   are windows and stay solid for now. Depends on:
   none. Crates: beui-components-styled, be-sdk-root, be-host.
7. **Glass in Space.** The host composites an offscreen window with its lowest glass layer left out and hands back
   that layer's panes with the texture. Any glass above it in the same window is drawn into the
   texture as from the front, since a window's layers are not drawn apart in 3D
   (projects/be3/plans/space_in_a_guest.md); floating windows and popups are windows of their own there. Space draws each panel's glass with be-lib-glass at the panel's
   pose, once per eye, over what is behind it in that eye's picture. Panels stay flat where
   they have glass, and a panel shown as a composition layer has none under it that the eye buffer
   does not draw. Done when: paintings and lavapipe images from the simulator show a panel from the front, the side and
   behind, and a second panel seen through its edge. Measure one eye against two and record it here
   against a 90 Hz frame. Depends on: projects/be3/plans/space_in_a_guest.md step 1. Crates: be-host,
   be-wasm-root-api, be-lib-glass, the Space guest.
8. **The system's own settings.** Automatic is solid too while the system asks for less transparency or more contrast, where the
   platform says so (macOS, Windows, GNOME and KDE by the desktop portal): each platform reports it as it reports the system's
   theme and motion. Done when: a host test turns the report on and finds plain fills, and On still draws glass; the platforms'
   code compiles. Depends on: none. Crates: be-lib-ui-preferences, the beui-platform crates, be-sdk-root, be-host.
9. **Nothing drawn under what is opaque.** Only if glass is measured to be slow on a real device. Of the 1,030 ms a small
   window dragged at 4K costs (107 without glass), 420 are the layers under the glass, 300 the glass, 75 its frost and
   45 the copies: 0.5 million pixels change, and what lies under the glass is drawn over as much more as it reaches, 1.0 million under
   the window and 1.6 million under the dock's slab. There the window's fill and the shell's screen are drawn whole,
   though opaque plates cover nearly all of them. `areas` (`src/root/window/glass.rs`) goes from the top down, so it can leave out
   what lies under the inside of a plate of an opaque slab and under an upright, square-cornered, opaque fill: by the
   pixels an estimated 150 to 200 ms less. A phone gains little: of the 220 ms its bar adds to a scroll, 150 are the glass over
   the page that moves. What is wrongly taken for opaque leaves a hole, so done when:
   `what_the_root_window_repaints_is_what_it_shows_drawn_whole` has plates, fills, turned and faded layers over each other, and the
   drag is measured again. Depends on: none. Crates: be-host, be-lib-glass.
10. **Glass cards.** As "Glass inside a page" has it. Done when: lavapipe
   images of Settings on a phone and a page of cards on the desktop, in every theme with glass; a test finds the same rects with glass off, a card
   in a card and a card over a picture solid; the scroll of 30 cards is measured, within its bound, and recorded here. The user picks from
   pictures before any of it is built. Depends on: step 1. Crates: beui-components-styled, beui-core, be-sdk-root, be-lib-glass, be-host.
11. **Bars in wide windows.** As "Bars in wide windows" has it, first floated and popped-out ones, then bands: `DockBarSurface` made of
   materials in every `DockMode`, and `DockBarBandFace` a `Seam`. Done when: a test in beui-dock-host's tests in beui-host finds a hosted bar's panes in a tiled dock,
   floated, in a band and popped out, and none in a dock that joins none; paintings of each with glass off;
   lavapipe images in the light, dark and OLED themes of a page scrolled under a floated bar and of a band, in the app window and, popped out, on the desktop; and a frame of that scroll is recorded
   here against the same with the bar solid. The user picks from pictures before bands are built. Depends on: none. Crates: beui-dock, beui-dock-host, beui-host.
12. **A window's edge told from what is under it.** A window has no line around it where it is glass, and its plate is the colour of the page or
   of the window it lies over, so its edge is hard to find: in dark and in light themes, over another window and over a page alike. The
   glass itself is to tell it, by its bevel, its sides, how it bends or what light it takes; never a line outside it, and never a shadow.
   Done when: lavapipe images in the light, dark and OLED themes have a window over another window's page, over an empty page and over a picture, moved
   to the middle and to each side of the display, and the user has picked the look from them; and a test finds each of a window's four
   sides apart from a page of its own colour. Depends on: none. Crates: be-lib-glass, be-lib-glass-look, beui-components-styled.
