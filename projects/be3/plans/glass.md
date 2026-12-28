# Glass

**Where it stands.** Steps 4 to 6, the rest of a phone, are next. The stacked bar floats over a phone's page as glass already, and
the page behind it is told its insets (projects/be3/guides/beui/docking.md, Modes); "How a phone is laid out" is what the
other bars and the bar's pieces are still to become. Steps 1 and 2 wait for projects/be3/plans/a_smaller_app_protocol.md, which
rewrites the types every view would report its glass in.

What is known and left so: Space draws with a `Glazier` of its own, since only one listener hears when glass is newly ready;
and the shade over the page beneath one that is moved aside (`back_shade`), which the dock draws itself, is not seen through a phone's bar.

Windows, title bars, tabs, tool bars and popups can be slabs of refracting glass, after
github.com/pfgithub/glassui: what lies behind bends through their edges, blurs behind frosted parts and
shifts as a window moves. It is for every host that draws with wgpu: the desktop
(`be-host --desktop`), the ordinary app window, phones, and Space last. On the web, and wherever it is
turned off, the same components paint solid colours.

The root's dock is glass already: its windows, title bars, tabs and menus, on the desktop and in the app window, and a phone's bar
(projects/be3/guides/apps/runtime.md, The layer list; `Material` and `Pane` in projects/be3/guides/beui/components.md;
projects/be3/decisions/the_host_draws_the_glass_under_a_view_which_only_says_where_it_is.md). What is left is every other
view's glass, a wallpaper to see through it, the desktop's bars, a phone's sheets and other bars, and Space.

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
- **What is written on glass can be read over any page:** at least 4.5 : 1. A material's stain bounds how light or dark the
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

- In a light theme the absorption is at 0.4 of its full strength (`TINT_IN_LIGHT`), since the full one outlines every
  piece in dark blue over a plain colour. Over a picture it is to be the full 1.34: the materials hold both, and the
  window says whether there is a picture behind.
- A field, tile or button lying on a `Panel` is to be filled with `ColorRole::OnPanel`, which is see-through so the
  colour behind the panel reaches it too: white at 8% in dark themes and 42% in light ones, hovered 17% and 63%, and the
  ordinary control colour in E-paper. It is the same with glass on or off.
- `ToolPill`, `Card`, dialogs and sheets are still plain `Frame`s. They choose a `Material` once their views can be glass.

### The desktop's bars and popovers

In points, in every theme and with glass on or off:

- The desktop's three bars (projects/be3/guides/desktop/shell.md, The bars) stay three movable dock bars. The
  band they share is 38 high and 8 from the display's edges, with outer corners of radius 10, and reads as one slab:
  `Chrome` tiles (the focused window's chip and an open popup's button `Active`, a hidden window's `Faint`) with
  `Bar` between, 0.5 apart.
- A popover is one `Panel` of radius 12.

### How a phone is laid out

The stacked dock (`DockMode::Stacked`), in points, in every theme and with glass on or off. The page has the
whole window, and the stacked bar floats over it at the top. Still to come:

- Every bar an app floats over its page is cut into pieces as the stacked bar is: 0.5 apart at its seams, and a button whose
  menu or sheet is open, or a chosen tool, `Active` and a piece of its own.
- On the files, the bar's middle holds the files' own controls in place of a name: the filter, then Add and the
  account. So there is one bar, not the stacked bar with the files' tool bar under it. The file
  tree declares them as a `DockBar` in a `Docking` of its own, marked `in_title`: the stacked bar shows such a bar in place
  of the icon, name and actions, and a tiled pane shows it as a band along its top, as the `Toolbar` is
  now. Its second row (Up and the path, `Location`) becomes the first row of the page and scrolls with it.
- A chat's message box becomes a `DockBar` along the bottom, which floats as a tab's other bars do.
- A sheet is a `Panel` of radius 22, 8 from the window's sides and bottom, with the stops sheets have
  today, and a scrim under it, so its glass shows the dimmed page.
- An editor's gathered side panels stay one foldable panel below its stage: a plate with its row of tabs, parted
  from the stage by a seam, as a tiled panel is.
- The compact dock and the tiled dock on a wide phone or tablet are laid out as a tiled window.

### Which frames of an app's view are glass

In the root's dock every pane is glass, each of the document's layers a slab of its own (`BeuiSurface::slabs`), and a pane
cuts a hole in whatever its surface drew beneath it. That is right where only other windows' frames lie beneath, whose
labels under a glass title bar are lost. In an app's view it is not: a menu over a page
would show what is under the window in place of the page. So there a `Frame` with an effect has it drawn only when it is either

- in the document's bottom layer or in a layer that escaped its window (`escape.rs`), with nothing of its own
  surface drawn under it but the holes of children; or
- a mark over the view's children (`AboveEmbeds`), with children under the whole of it, such as a bar over a placed page.

An editor's tool bar needs neither: its owner draws all of it (`ToolPill`, grip included), in a view of its own
where the editor's dock is joined, so its panes are that view's plain ones.

Any other overlay drawn in the same surface as what it covers paints solid: a bar over content its own app
draws, a bar of the dock's own floated over an edge, or a revealed hidden tool bar of the desktop's, until one or the other has a view of its own. The core
decides it from what it painted, so no component asks.

### Glass inside a page

A page is full of pieces that could be slabs: cards first, then the group boxes of Settings, the tiles of the launcher and the gallery,
buttons and selects lying on a page, toasts.

- **What lies behind.** Mostly the page's own plain colour, so there is nothing to see through such a card and frost shows only that colour. Its
  look is all in its edges: the bevel with the lamps on it, the sides that face the middle, and those changing as the page scrolls
  past the eye. So a card needs a stain that parts it from the page, as `Panel` has.
- **Which may be glass.** A card on a plain page is a `Frame` in the document's bottom layer with nothing of its own surface under it, so
  the rule above has it already. Two cases need more: a card in a card, whose outer pane is under it, is a
  piece of the same slab, not a slab on it; and a card over a picture its own page draws has to stay solid, or the picture
  goes to a view or layer of its own.
- **What it may cost.** A page of 30 cards scrolling redraws all of them each frame. The bound the step must hold: with 30 cards in sight
  at a phone's 390 by 844 at 3 the frame takes at most 1.5 times what it takes with them solid, and a card nothing moved in costs nothing. A card over a plain
  colour can be drawn without a copy or frost: only its rim of bevel and side is traced, and the rest filled.
- **What lies in it.** Tracks, fields and lines are filled with colours made for a solid card, and some are the very colour of a dark
  glass one. They need `OnPanel` (What the materials lack).
- **Only the paint changes.** The same rects and radii with glass off.

### The edge of a sliding page

A page that slides over another (`BackSlide` and the dock's own slides) stays solid. Its leading edge is a slab's: a little of the lamps' light along it and, while it is
on the far side of the window's middle, its side in perspective, which is 2 points wide where the page starts. It is nearly what a slide
looks like today, by the geometry and light of the bars and not a second effect. Only that strip is traced: the page is not sampled and
nothing is frosted. It is the same in every styled slide, the floating bar stays over it and still, and with glass off and in E-paper a slide looks
as it does today.

### The app protocol (be-sdk-api)

- `ScreenRequest.effects`: the names of the effects the host draws under this view, of which glass is the only one yet. The root names it for
  windows, anchored views, the shell's own view and a joined dock's bars (`ChildContent::DockTab` of a bar), on hosts that
  can draw it. It never does for a child placed in another editor's content, which may be zoomed, turned or shown as a picture.
- `FrameReport.effects`: the view's panes, bottom first, each the name of its effect, an `EffectPane` (be-lib-ui-types: a rect,
  four corner radii, the plain colour shown where the effect is not drawn, and parameters as bytes), and `above`: how many of the view's
  `ChildPlacements.children`, from the first, the pane lies over, whichever layer each asks for and whether or not it is
  shown. 0 is a plate, under them all; a stacked bar lies over the page. It names nothing of beui's or of glass's, and any framework can fill it. The
  host draws nothing for an effect or parameters it does not know, which come from an app and may be anything.
- `ChildPlacement.insets`: how much of the child its placer covers at each edge. `ScreenRequest.insets` is that, as
  the root sends it to the child's view, with what covers the placer at the same edges of the window added. The app keeps content clear of it.

The panes shown are those of the frame whose texture is shown, as `floating_painted` must be, so
glass and content never part during a resize.

### Views' glass in the layer list

be-sdk-root lists a view's glass from its report before the first of the
view's children that lie below it, not just before the view's own layer, as `Stack::lie_on` does for the root's dock.
Panes over some of the children
(`above`) are a slab of their own, listed right after the last child they lie over. `Children::layers`
(`be-sdk-root/src/children.rs`) must list the children below in the order of `ChildPlacements.children`, or a count means nothing.
A joined bar's own glass is listed just before the bar's view, over the stage, since a glass layer is always listed with
the view it is of. The order is glass, children with any glass between them, the
view, children above it (and the wallpaper before the glass; Wallpaper, below).

Glass over its own view's children (`above` more than 0) lies close to them: a bar's back (a joined tool bar's too) half
a thickness over what it covers, since a bar on a page looks wrong floating high above it. Its frost's radius is the frost
amount · (0.75 + the distance), or the page's words show through a bar. An anchored view's glass lies right on
the slab under it, or two and a half thicknesses over a page. Damage widens around glass that lies close by only its bevel and its
frost's radius, about 40 points, so a page scrolling on a phone copies and blurs two strips and not the screen, where a
window's glass reaches 80 (`be_lib_glass::REACH`).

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

1. **Panes of every view.** The window's offer and report in beui-core, `ScreenRequest.effects`
   and `FrameReport.effects`, and the views' glass in the layer list. `Card`, dialogs, sheets and `ToolPill` choose
   materials, and `OnPanel` is added. Done
   when: a test in be-sdk-root offers glass and finds an app's panes on its window's and popup's
   layers and on a joined dock's bars, none on any other placed child's, and the frame's own panes on a resize; an in-window overlay
   paints solid; an `AboveEmbeds` mark wholly over a child reports a pane listed over that child and under the next, with
   children of different kinds and one not shown among them; tests of `changed_area` cover damage under glass that lies close,
   and lavapipe images a bar lying close over a page's text in a light and a dark theme.
   projects/be3/guides/apps/framework.md and projects/be3/guides/apps/runtime.md describe both fields. Crates: beui-core, beui-view,
   beui-components-styled, beui-dock, be-sdk-api, be-sdk, be-sdk-beui-platform-api, be-sdk-beui-platform, be-sdk-beui,
   be-sdk-app-host, be-sdk-root, be-lib-layers, be-lib-glass, be-host.
   Depends on: projects/be3/plans/a_smaller_app_protocol.md.
2. **The desktop's bars.** Laid out as above and made of materials. Done when: paintings of the desktop with its bars in
   every theme. Depends on: step 1. Crates: be-app-desktop, beui-dock, beui-dock-host.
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
6. **Glass on the rest of a phone.** The stacked bar is glass; the other bars over the page and the sheets, which apps' views draw, are
   to be. The root offers glass to a phone's shell, bars and sheets. Done when: a host test at a
   phone's size finds the format bar's panes over the page and a sheet's over both; scrolling
   the page redraws the page and the bars within their reach, and lays neither bar out; lavapipe images of a page scrolled under both bars
   in the light, dark and OLED themes; and the Android build compiles with it. Record here, from lavapipe, a frame of scrolling
   against the same with glass off. Depends on: steps 1, 4 and 5. Crates: beui-dock-host, be-sdk-root, be-host.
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
10. **Glass cards.** As "Glass inside a page" has it: `Card`, then the others there that are worth it. Done when: lavapipe
   images of Settings on a phone and a page of cards on the desktop, in every theme with glass; a test finds the same rects with glass off, a card
   in a card in its slab, and a card over a picture solid; the scroll of 30 cards is measured, within its bound, and recorded here. The user picks from
   pictures before any of it is built. Depends on: step 1. Crates: beui-components-styled, beui-core, be-sdk-root, be-lib-glass, be-host.
11. **The edge of a sliding page.** As above. Done when: lavapipe images of the edge at a quarter, a half and three quarters of
   the way, in the dark, OLED and light themes, and of a slide with glass off as it was; a test finds that a step of a slide traces only the edge's strip.
   The user sees pictures before any of it lands. Depends on: step 1. Crates: beui-components-styled, beui-dock-host, be-lib-glass, be-host.
