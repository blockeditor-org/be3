# Glass

Depends on: none at the plan level; see each step.

**Waiting, so start none of it unasked.** Steps 1 and 2 wait for projects/be3/plans/a_smaller_app_protocol.md,
which rewrites the types every view would report its glass in. Steps 4 and 5 wait for the design of the phone that the user is
working on, which replaces "How a phone is laid out" below where they differ. Until step 5 Android's host offers no glass
(`Device::effects`).

Windows, title bars, tabs, tool bars and popups can be slabs of refracting glass, after
github.com/pfgithub/glassui: what lies behind bends through their edges, blurs behind frosted parts and
shifts as a window moves. It is for every host that draws with wgpu: the desktop
(`be-host --desktop`), the ordinary app window, phones, and Space last. On the web, and wherever it is
turned off, the same components paint solid colours.

The root's dock is glass already: its windows, title bars, tabs and menus, on the desktop and in the app window
(projects/be3/guides/apps/runtime.md, The layer list; `Material` and `Pane` in projects/be3/guides/beui/components.md;
projects/be3/decisions/the_host_draws_the_glass_under_a_view_which_only_says_where_it_is.md). What is left is every other
view's glass, a wallpaper to see through it, the desktop's bars, phones and Space.

**A view reports its glass panes, and what composites the view draws them under its surface.** Text and
content stay pixels on a surface that is transparent where the panes are. Only the host holds
every window's pixels, so only it can refract them.

## The mock-up

The look was settled in a browser mock-up drawn with WebGPU, over several rounds with the user. This plan
builds that look. In projects/be3/plans/glass/, all of it deleted when this plan is done:

- `look.jpg`: what the desktop looks like. Top: dark and light, with a popover open. Middle: from the side, as
  Space will see it, and dark OLED. Bottom: close-ups of the edges. Look at it first.
- `look-app.jpg`: what be3 looks like without a wallpaper. Top: four phones, with a chat, a page with its menu
  open, the sheet of open tabs, and pictures under a menu in dark OLED. Bottom: the app window.
- `glass.wgsl`: the shader, which be-lib-glass's is ported from but for glass that lies close and content seen from
  behind. `trace` follows a ray through a window's pieces, `windowHit` and
  `pieceHit` meet them, `beneath`, `beyondClear` and `beyondFrost` read what is behind, `stain` and `glow` hold
  every material's colouring, `lamps` is the light on polished edges, `plain` picks the pixels one ray is enough
  for, and `plateVertex` with `plateFragment` draws the flat of plates.

The mock-ups, live, are https://claude.ai/artifact/QzP6cdNDW273TFK8J8MbNa ("Glass desktop mock-up", whose
"As the app" button fills the screen with one of its windows) and
https://claude.ai/artifact/Mggpz6zHk3wtfErPWFH1BM ("Glass phone mock-up"). They are private to the user, so
they open only for a session on their account: `list_files` and `read_file` of the claude-artifacts
tools read their files, `desktop.js` with the window layout and `app.js` with the phone's among them.
Nothing below needs them. The phone's tilt, which leans the eye with the device, is not part of this plan.

In the mock-up a layer is a "pane" and what this plan calls a pane is a "piece". Its kinds are this plan's
materials: `PLATE` Plate, `CLEAR` Clear, `FROST` Chrome, `ACTIVE` Active, `FAINT` Faint, `PANEL` Panel,
`RED` Danger. Where it differs from this plan, follow the plan:

- It chooses looks by kind and theme in the shader. Here a pane carries its look (be-lib-glass-look's `GlassLook`) and the `Material`s give the
  values: the stain from `stain`, the glow from `glow`, frost from `trace`'s `spread`, the edge colour from
  `edgeColor`, the absorption from `trace`'s `exp`, and the grey an OLED theme has for each from `cool`.
- It reads the wallpaper as a texture of its own (`wall`, `wallAt`, `beneath`'s `bare`, `lamps`' `around`), since it
  knows there is one. Here what is behind is only what was drawn so far. A ray that leaves that
  picture takes its nearest edge on a desktop, and in Space the light Space gives.
- It prints content in the ray tracer (`printed`, `printAt`). Here the surface is a quad drawn
  over the slab, except in Space, where text on frosted glass is also seen through the slab from
  behind.
- `paperFragment` and `PAPER` are its E-paper look, which here is the solid one.
- Its dark OLED wallpaper (`brightness` 0.42) is a choice for the wallpaper, not of the glass.

## Rules

- **Two looks, no third.** Glass, or solid. A flat imitation (tint, blur and drawn side walls) was
  tried and set aside as not good enough. So were windows of paper, card, brushed and smooth metal and glazed
  ceramic: glass was the clear choice, and what was worth keeping of the metal, light on its polished edges, is
  part of the glass.
- **Glass casts no shadows.** Shadows between windows were tried and did not add enough. Edges tell layers apart.
- **Glass takes the colour of what is behind it.** Nothing is laid over what shows through; only its brightness is held to
  where text can be read, so a picture scrolling under a bar shows its colours, and black stays black.
- **Two designs of the chrome, no third.** A window on the desktop, a Space panel and the ordinary app window are
  one design, the dock's tiled one, from the same faces. The phone's is the other, the stacked one.
  Nothing is laid out differently to show glass off.
- **The glass depends on where the window is.** On a screen, one eye sits in front of the middle of
  each display, so a window's edges bend differently as it moves. A look that ignores the
  position loses the effect.
- **In Space it is real 3D,** drawn from each eye for whatever angle it is seen from, never a
  picture made for one viewpoint and put on a panel.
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
  `Clear` between, 0.5 apart.
- A popover is one `Panel` of radius 12.

### How a phone is laid out

The stacked dock (`DockMode::Stacked`), in points, in every theme and with glass on or off. The page has the
whole window. Its bars float over it, and it scrolls under them, clear of them at rest:

- The stacked bar is 46 high, 8 from the window's sides and from the safe area's top, with round ends. It is one
  slab of `Chrome` cut 0.5 apart into Back (50 wide), the icon and name (what is left), the
  tab's pinned actions with More (44 each, one piece), and the count of open tabs (50). A button whose menu or
  sheet is open, and a chosen tool, is `Active` and a piece of its own.
- On the files, the bar's middle holds the files' own controls in place of a name: the filter, then Add and the
  account, then the count. So there is one bar, not the stacked bar with the files' tool bar under it. The file
  tree declares them as a `DockBar` in a `Docking` of its own, marked `in_title`: the stacked bar shows such a bar in place
  of the icon, name and actions, and a tiled pane shows it as a band along its top, as the `Toolbar` is
  now. Its second row (Up and the path, `Location`) becomes the first row of the page and scrolls with it.
- While the dock is stacked, a tab's `Beside` bars are drawn over the page at the same edge, and their saved placement
  stays as it is. One along the bottom (the text editor's format bar, the canvas's tools, and a chat's message
  box, which becomes a `DockBar`) is the same slab 8 from the window's bottom, above the gesture bar and the
  keyboard. One along the top (the database's, the map's, the PDF's, the canvas's zoom) is 40 high, 8 below the
  stacked bar, at its alignment. Their buttons scroll sideways when they do not fit.
- A sheet is a `Panel` of radius 22, 8 from the window's sides and bottom, with the stops sheets have
  today, and a scrim under it, so its glass shows the dimmed page. A menu that is not a sheet is a `Panel` of radius 18.
- An editor's gathered side panels stay one foldable panel below its stage: a plate with its row of tabs, parted
  from the stage by a seam, as a tiled panel is.
- The compact dock and the tiled dock on a wide phone or tablet are laid out as a tiled window.

A page needs the room its bars cover. The dock places the tab's child over the whole body and tells it that room
(`ChildPlacement.insets`, which the root hands on as `ScreenRequest.insets`), and the app's window offers it on as beui's insets
(projects/be3/guides/beui/core.md), joined to the safe area and the keyboard. A scroll takes them; a canvas fits what
it fits inside them and draws edge to edge; and content that takes none is placed inside them, so an app that does
nothing has its bars over its own background, clear of its content. Insets are for bars that take a whole edge, the
stacked bar and any bar drawn over the page in place of a band. A small bar floated over a part of an edge is
still told as `covers`, which `keep_clear` keeps a canvas's fitted content out of.

### Which frames of an app's view are glass

In the root's dock every pane is glass, each of the document's layers a slab of its own (`BeuiSurface::slabs`), and a pane
cuts a hole in whatever its surface drew beneath it. That is right where only other windows' frames lie beneath, whose
labels under a glass title bar are lost. In an app's view it is not: a menu over a page
would show what is under the window in place of the page. So there a `Frame` with an effect has it drawn only when it is either

- in the document's bottom layer or in a layer that escaped its window (`escape.rs`), with nothing of its own
  surface drawn under it but the holes of children; or
- a mark over the view's children (`AboveEmbeds`), with children under the whole of it. This is a phone's
  stacked bar over the page.

An editor's tool bar needs neither: its owner draws all of it (`ToolPill`, grip included), in a view of its own
where the editor's dock is joined, so its panes are that view's plain ones.

Any other overlay drawn in the same surface as what it covers paints solid: a bar over content its own app
draws, a bar of the dock's own floated over an edge, or a revealed hidden tool bar of the desktop's, until one or the other has a view of its own. The core
decides it from what it painted, so no component asks.

### The app protocol (be-sdk-api)

- `ScreenRequest.effects`: the names of the effects the host draws under this view, of which glass is the only one yet. The root names it for
  windows, anchored views, the shell's own view and a joined dock's bars (`ChildContent::DockTab` of a bar), on hosts that
  can draw it. It never does for a child placed in another editor's content, which may be zoomed, turned or shown as a picture.
- `FrameReport.effects`: the view's panes, bottom first, each the name of its effect, an `EffectPane` (be-lib-ui-types: a rect,
  four corner radii, a fill and parameters as bytes), and `above`: how many of the view's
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
window's glass reaches a fifth of the display's height (`be_lib_glass::reach`).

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
4. **The phone's bars over the page.** Still solid: the stacked dock laid out as above, the page's child over the
   whole body with its insets, `in_title` bars and the files' controls as one, the chat's message box as a `DockBar`,
   and every `Beside` bar drawn over the page while the dock is stacked. Apps report the scrims under their overlays
   (`FrameReport.scrims`), but nothing on the root's side reads them: the root lists each as a fill over the
   view and its children, under the overlay's own view.
   Done when: paintings in every theme of a page at rest at its top and bottom and scrolled half way, of the files, of a canvas, of a
   sheet, and of the format bar over the keyboard; a test finds an app that takes no insets laid out clear
   of the bars, and one that focusing a field or finding text under a bar scrolls it clear. projects/be3/guides/apps/editor.md
   (Phones) and projects/be3/guides/beui/docking.md (Modes) describe it. Depends on: projects/be3/plans/a_smaller_app_protocol.md, and the user's design of the phone. Crates: be-sdk-api, be-sdk-app-host, be-sdk-root, be-sdk-beui-platform-api,
   be-sdk-beui-platform, be-sdk-beui, beui-dock-host, beui-dock, beui-components-unstyled, beui-components-styled, be-app-workspace,
   beui-dock-state, be-app-chat, be-app-file-tree, be-app-text, be-app-infinite-canvas.
5. **Glass on the phone.** The dock marks the stacked bar as over the children (`AboveEmbeds`), the
   root offers glass to a phone's shell, bars and sheets, and Android's host says it can draw it. Done when: a host test at a
   phone's size finds the stacked bar's and the format bar's panes over the page and a sheet's over both; scrolling
   the page redraws the page and the bars within their reach, and lays neither bar out; lavapipe images of a page scrolled under both bars
   in the light, dark and OLED themes; and the Android build compiles with it. Record here, from lavapipe, a frame of scrolling
   against the same with glass off. Depends on: steps 1 and 4. Crates: beui-dock-host, be-sdk-root, be-host.
6. **Glass in Space.** The host composites an offscreen window with its lowest glass layer left out and hands back
   that layer's panes with the texture. Any glass above it in the same window is drawn into the
   texture as from the front, since a window's layers are not drawn apart in 3D
   (projects/be3/plans/space_in_a_guest.md); floating windows and popups are windows of their own there. Space draws each panel's glass with be-lib-glass at the panel's
   pose, once per eye, over what is behind it in that eye's picture. Panels stay flat where
   they have glass, and a panel shown as a composition layer has none under it that the eye buffer
   does not draw. Done when: paintings and lavapipe images from the simulator show a panel from the front, the side and
   behind, and a second panel seen through its edge. Measure one eye against two and record it here
   against a 90 Hz frame. Depends on: projects/be3/plans/space_in_a_guest.md step 1. Crates: be-host,
   be-wasm-root-api, be-lib-glass, the Space guest.
