# Glass

Depends on: none at the plan level; see each step.

Windows, title bars, tabs, tool bars and popups can be slabs of refracting glass, after
github.com/pfgithub/glassui: what lies behind bends through their edges, blurs behind frosted parts and
shifts as a window moves. It is for every host that draws with wgpu: the desktop
(`be-host --desktop`), the ordinary app window, phones, and Space last. On the web, and wherever it is
turned off, the same components paint solid colours.

**A view reports its glass panes, and what composites the view draws them under its surface.** Text and
content stay pixels on a surface that is transparent where the panes are. Only the host holds
every window's pixels, so only it can refract them.

## The mock-up

The look was settled in a browser mock-up drawn with WebGPU, over several rounds with the user. This plan
builds that look. In projects/be3/plans/glass/, all of it deleted when this plan is done:

- `look.jpg`: what the desktop looks like. Top: dark, and light with a popover open. Bottom: from the side, as
  Space will see it, and close-ups with the glass made 24 points thick. Look at it first.
- `look-app.jpg`: what be3 looks like without a wallpaper. Top: three phones, with a chat, a page with its menu
  open and the sheet of open tabs. Bottom: the app window.
- `glass.wgsl`: the shader, ready to port. `trace` follows a ray through a window's pieces, `windowHit` and
  `pieceHit` meet them, `beneath`, `beyondClear` and `beyondFrost` read what is behind, `veil` holds
  every material's tint, `plain` picks the pixels one ray is enough for, and `plateVertex` with
  `plateFragment` draws the flat of plates.
- `glass.js`: what drives it. `render` turns windows in points into slabs, and `look` draws one eye's
  picture: the copy and its smaller levels, the scissors, what is drawn again and the picture kept of
  unchanged windows.

The mock-ups, live, are https://claude.ai/artifact/QzP6cdNDW273TFK8J8MbNa ("Glass desktop mock-up", whose
"As the app" button fills the screen with one of its windows) and
https://claude.ai/artifact/Mggpz6zHk3wtfErPWFH1BM ("Glass phone mock-up"). They are private to the user, so
they open only for a session on their account: `list_files` and `read_file` of the claude-artifacts
tools read their files, `desktop.js` with the window layout and `app.js` with the phone's among them.
Nothing below needs them. The phone's tilt, which leans the eye with the device, is not part of this plan.

In the mock-up a layer is a "pane" and what this plan calls a pane is a "piece". Its kinds are this plan's
materials: `PLATE` Plate, `CLEAR` Clear, `FROST` Chrome, `ACTIVE` Active, `FAINT` Faint, `PANEL` Panel,
`RED` Danger. Where it differs from this plan, follow the plan:

- It chooses looks by kind and theme in the shader. Here a pane carries its look and the theme holds the
  values: tints from `veil`, frost from `trace`'s `spread`, the edge colour from `edgeColor`. `veil` has
  no value for `PLATE`, whose colour is its content's background: a tint of the theme's `Background`
  at full cover.
- It reads the wallpaper as a texture of its own (`wall`, `wallAt`, `beneath`'s `bare`), since it
  knows there is one. Here what is behind is only what was drawn so far. A ray that leaves that
  picture takes its nearest edge on a desktop, and in Space the light Space gives.
- It prints content in the ray tracer (`printed`, `printAt`). Here the surface is a quad drawn
  over the slab, except in Space, where text on frosted glass is also seen through the slab from
  behind.
- `paperFragment` and `PAPER` are its E-paper look, which here is the solid one.
- Its dark OLED wallpaper (`brightness` 0.42) is a choice for the wallpaper, not of the glass.

## Rules

- **Two looks, no third.** Glass, or solid. A flat imitation (tint, blur and drawn side walls) was
  tried and set aside as not good enough.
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
- **Components don't ask.** Nothing above the base primitive checks whether glass is on, and layout
  is the same either way.

## The design

### Materials and `Pane` (beui-components-styled)

`Material` is a token beside `ColorRole`: `Plate` (what content lies on), `Clear` (the empty
rest of a title bar or bar), `Chrome` (tabs and bar parts), `Active` (the selected or focused one), `Faint` (a hidden
window's chip), `Panel` (menus and popovers) and `Danger` (close). Each theme gives each material:

- a tint: a colour and how much of it covers what is behind, blended as linear light. Full cover is a
  plate, which nothing shows through;
- a frost amount, 0 for clear: 0.085 for tabs and bar parts, 0.16 for `Panel`;
- an edge colour, which the light in its bevels takes: blue, red for `Danger`;
- how strongly glass absorbs light along its way through it: 1.34, but 0.4 in a light theme over a plain
  colour, where the full strength outlines every piece in dark blue. The light theme's materials hold
  both, and the window's offer says whether there is a picture behind;
- a solid `ColorRole` with an optional border, for when it is not glass.

A theme may give no glass at all: E-paper gives none.

`Pane material=…` is the styled component: a radius, a border and children as `Frame` has, and
hovered and pressed looks from the theme. `Frame` stays the plain fill. The dock's faces
(`beui-dock-host/src/styled.rs`: `DockChromeFace`, `tab_fill`, `bar_fill`, `bar_rule`, the title and
side bars) and `ToolPill` choose a `Material` where they now choose a `ColorRole`.

### How a tiled window is laid out

In points, in every theme and with glass on or off:

- A window's title bar is the row of tabs along its top, 28 high, with no bar above it. Every other
  panel's tabs are a row the same height.
- A panel's shown tab and its body are one `Plate`: the tab reaches down into the body with no line
  between, in the content's background. Its other tabs are `Chrome` tiles, and the empty rest of the
  row is `Clear`, with the shown tab's More a `Chrome` tile (32 wide) at its end.
- Every row starts with its panel's grip (20 wide, `Clear`), as every pane with a bar has one today: it carries the
  panel, its menu locks the panel, and it shows a lock while locked. It is kept in the app window as on the
  desktop.
- A floating window's close button (34 wide) is `Danger` at the right end of its title bar. In the home window a panel
  whose every tab can close has a `Chrome` one there instead, as it has Close pane today.
- A side bar (`DockSideBar`) is the same row turned: grip, tabs, `Clear`, More, down the panel's side, as wide as today,
  its shown tab reaching sideways into the body. A bare pane has no row, and is a plate.
- Panels are parted by a 5 seam with no pane in it, so what is behind the window shows, bare,
  between two pieces of glass. In a window without glass it is filled with `Border`, or `Background` in the
  E-paper theme (the base primitive's `Behind`, below). The seam is what a splitter drags, with 3 more taken either side.
- Pieces in a row stand 1.5 apart. The window's outer corners have radius 9, a shown tab's top 7,
  another tab's top 4, and corners between pieces 2 or 3.
- The focused window's shown tab has a 2 high accent line at its top and an accent icon. Focus changes no
  glass.
- The desktop's three bars (projects/be3/guides/desktop/shell.md, The bars) stay three movable dock bars. The
  band they share is 38 high and 8 from the display's edges, and reads as one slab: `Chrome` tiles (the focused
  window's chip and an open popup's button `Active`, a hidden window's `Faint`) with `Clear` between.
- A popover is one `Panel` of radius 12, and controls in it are ordinary solid ones.

**The app window is this same window.** It is the dock's home window, which the faces already tell from a
floating one by their handles' `floating`: the system around it moves, resizes and closes it, so it
has no window close button, resize edge or rounded corner. Its tabs, grips, seams and menus are the same. Behind
it is the plain colour a window without glass fills its seams with, which it reports as its `backdrop`. With so
little behind it, its glass is lit edges and blurred menus, and that is enough.

### How a phone is laid out

The stacked dock (`DockMode::Stacked`), in points, in every theme and with glass on or off. The page has the
whole window. Its bars float over it, and it scrolls under them, clear of them at rest:

- The stacked bar is 46 high, 8 from the window's sides and from the safe area's top, with round ends. It is one
  slab of `Chrome` cut 1.5 apart into Back (50 wide), the icon and name (what is left), the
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
(`ChildPlacement.insets`, which the root hands on as `ScreenRequest.insets`), and the app's window offers it on as the insets of
projects/be3/plans/beui_insets.md, joined to the safe area and the keyboard. A scroll takes them; a canvas fits what
it fits inside them and draws edge to edge; and content that takes none is placed inside them, so an app that does
nothing has its bars over its own background, clear of its content. Insets are for bars that take a whole edge, the
stacked bar and any bar drawn over the page in place of a band. A small bar floated over a part of an edge is
still told as `covers`, which `keep_clear` keeps a canvas's fitted content out of.

### The base primitive (beui-view, beui-core)

The base `Frame` takes one more prop, `glass`: concrete values of a tint, a frost and an edge colour. It
is no new base node (projects/be3/decisions/beui_base_layer_kept_small.md). A `Frame` with it either

- reports its rect, corner radii and look to its window's output and paints no fill or outline, or
- paints its fill and outline as any `Frame`.

A `Frame` can also be marked `Behind`: it paints its fill only while its window is offered no glass, and
never counts as drawn under a pane. The dock's chrome fill (`DockChromeFace`) and its seams are these.

Glass can only show what lies under its surface, so a `Frame` with it is glass when its window is offered glass
and it is either

- in the document's bottom layer or in a layer that escaped its window (`escape.rs`), with nothing of its own
  surface drawn under it but the holes of children; or
- a mark over the view's children (`AboveEmbeds`), with children under the whole of it. This is a phone's
  stacked bar over the page.

An editor's tool bar needs neither: its owner draws all of it (`ToolPill`, grip included), in a view of its own
where the editor's dock is joined, so its panes are that view's plain ones.

Any other overlay drawn in the same surface as what it covers paints solid: a bar over content its own app
draws, a bar of the dock's own floated over an edge, or a revealed hidden tool bar of the desktop's, until one or the other has a view of its own. The core
decides it from what it painted, so no component asks. The offer
is a signal of the window's, as `opens_windows` is, so turning glass on or off repaints and lays
nothing out. The HTML core and standalone programs offer none.

A window with a glass pane clears to nothing. A floating window reports no `backdrop` then (`shows_through`), so what is
under it shows. The home window reports its plain colour, `Border` (`Background` where it is stacked), which the
root fills under the window's glass as it fills a `backdrop` under a view's children today.

### The app protocol (be-sdk-api)

- `ScreenRequest.glass`: whether the host draws glass under this view. The root says so for
  windows, anchored views, the shell's own view and a joined dock's bars (`ChildContent::DockTab` of a bar), on hosts that
  can draw it. It never does for a child placed in another editor's content, which may be zoomed, turned or shown as a picture.
- `FrameReport.glass`: the view's panes, bottom first, each a rect, four corner radii, a tint (a
  colour with alpha), a frost amount, an edge colour and its strength, and `above`: how many of the view's
  `ChildPlacements.children`, from the first, the pane lies over, whichever layer each asks for and whether or not it is
  shown. 0 is a plate, under them all; a stacked bar lies over the page. It names nothing of beui's, and any framework can fill it.
- `ChildPlacement.insets`: how much of the child its placer covers at each edge. `ScreenRequest.insets` is that, as
  the root sends it to the child's view, with what covers the placer at the same edges of the window added. The app keeps content clear of it.

The panes shown are those of the frame whose texture is shown, as `floating_painted` must be, so
glass and content never part during a resize.

### The layer list (be-lib-layers)

Glass is a layer of its own: `Surface::Glass` shows no surface, only its panes (`Layer.glass`), as
`Surface::Fill` shows only a fill, with an id hashed from the layer it is under (`LayerId::glass_of`,
as `fill_of`) and no input. be-sdk-root lists it from the view's report before the first of the
view's children that lie below it, not just before the view's own layer: children lie under their
placer (projects/be3/decisions/a_child_lies_under_its_placer_unless_it_takes_its_frame_or_is_placed_above.md),
so a plate drawn later would cover the program in the window. Panes over some of the children
(`above`) are a glass layer of their own, listed right after the last child they lie over, with an id hashed
with that count. `Children::layers` (`be-sdk-root/src/children.rs`) lists the children below by kind today: blocks, host
panels, program windows, joined tab bodies. It must list them all in the order of `ChildPlacements.children`, or a count means nothing.
A joined bar's own glass is listed just before the bar's view, over the stage, since a glass layer is always listed with
the view it is of. The order is glass, children with any glass between them, the
view, children above it (and the wallpaper before the glass; Wallpaper, below). Panes are in the view's surface's pixels, as `clip` is.

Glass shows what is under it from past its own edges, so what changed must widen: damage under a
glass layer, within its reach, damages it, from the bottom layer up, so glass over glass is covered. The
reach is handed to what widens: a fifth of the display's height for a window's glass, as in the mock-up, and
for glass that lies close (The glass crate, below) its bevel and its frost's radius, about 40 points, so a page scrolling on a
phone copies and blurs two strips and not the screen. The host finds what
changed with `changed_area` (`be-host/src/root/window.rs`), not with `WindowLayers::damage`, which beui's
own composited windows use, so `changed_area` is what widens.

### The compositor (be-host)

`ShownLayers` and `Offscreen` (`be-host/src/root/window.rs`) become a compositor of their own: given
a window's layers and what each shows, it draws them into a texture it keeps, bottom first, and the
window's pass copies that. `Draw::prepare` is handed an encoder already, which `ShownLayers` does
not use, so the work fits there. `Offscreen::show` draws layers to a texture today and becomes the
same code.

At a glass layer it copies what is drawn so far, within the glass's reach, makes the blur's
smaller levels where a pane is frosted, and draws the slab. The view the glass is of, and the children
placed in it (a program window's among them), are clipped to a plate's flat face where they lie over
one, but the views anchored to it are not. Without glass
in the list it keeps the single pass and the direct draw of today, so Off costs nothing.

### The glass crate (`be-lib-glass`)

Slabs, eyes, and the picture behind them, in; pixels out. It knows wgpu and be-lib-geometry, and
nothing of windows, layers, themes or apps. A slab is a pose in 3D, a size and its panes. Thickness,
bevel, refractive index and the distances between slabs are its constants, not a theme's or an
app's, so all glass is one glass. The compositor turns glass layers into slabs facing the screen, spaced
as `faceOf` in the mock-up spaces them: closer together the more there are, so none reaches the
plane the lowest picture is on. Glass over its own view's children (`above` more than 0) and an anchored
view's glass lie close instead: a bar's back (a joined tool bar's too) half a thickness over what it covers, and the anchored view's
two and a half. A bar on a page looks wrong floating high above it. Space gives slabs as its panels hang.

It must also run in a wasm guest on be3:gpu, since Space will be one.

What the mock-up settled:

| | |
|---|---|
| Slab | 10 points thick; refractive index 1.52; bevel 16% of half the thickness |
| Eye | over the display's middle, seeing the display at 1.2 times its height away |
| Rays | intersect flat faces exactly; march only bevels and rounded corners |
| Front face | sized for its depth so it shows exactly on the layer's own rect, so content is one texel a pixel and presses need no mapping |
| Plates | draw their flat inside as a plain quad, not through the ray tracer, which is most of the area |
| Edge colour | light is absorbed along its way through (`exp(-(0.70, 0.19, 0.035) · strength · length)`, longer at bevels), which makes the blue |
| Reflected light | `softLight`'s, whose `env` is the picture behind, or over a plain colour that colour, so a bar takes no tint from another panel |
| Frost | 12 blurred taps, spread 0.085 of the distance behind the glass, 0.16 for panels. Glass that lies close adds 0.75 to that distance (with the eye 6.15 from the lowest picture), or the page's words show through a bar |
| Samples | one ray where `plain` says so; at bevels and edges 8, or 4 from 1.5 pixels a point |
| Clear glass in a dark theme | tinted dark too (about 78% cover), or bright wallpapers glare through |
| Copies and blurs | limited to the damaged area; moving a window redraws only it and the glass that can see it |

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

### When it is on

A device's display setting, `glass`: Automatic, On or Off. The host says once whether it can draw glass and
whether its GPU is hardware (`be3:root`, beside `draws`), and the root settles it with the setting and makes
the offer. Automatic is on with a hardware GPU, on the desktop, in an app window and on a phone, and off for
software rendering and E-paper displays. A host that cannot
draw glass (the web, where layers are canvases placed by CSS) offers it no view, whatever the
setting says.

### What went wrong in the mock-up

- Drawing every window again on each move was too slow, and so was drawing whole windows: keep one
  picture of the lowest unchanged ones, and copy, blur and draw only inside the damage.
- Waiting for the GPU to finish before starting the next frame made drags stutter although each frame
  took under 5 ms. Pace by the display.
- A reflection over content turned OLED black grey, so content has none.
- A bar's label mirrored in its own edges looked like a ghost of the text over a plain colour. Drawing the
  surface over the slab, as this plan does, leaves it out.
- The app window was first drawn as bars floating over full-height panels. It was a third design to maintain, and was
  dropped for the desktop's window.
- Content over a bevel looks wrong, and so did a fixed 1 px inset made to avoid it.

## Steps

1. **The compositor on its own.** Move `ShownLayers`, `Offscreen`'s drawing and what they need out of
   `window.rs` into one module that composites a layer list into a target, used by the
   window and by offscreen windows. It draws as today; the kept texture comes with step 5. Done when: no painting changes, and `the_root_window_redraws_only_the_layers_a_frame_changed` still
   holds. Crates: be-host.
2. **`Material` and `Pane`, solid.** The base primitive with its solid look on both cores, the styled
   component, each theme's materials, and the dock's faces and `ToolPill` moved onto them, laid out as today.
   No glass is offered yet. Done when: paintings of beui-demo's page for it in every theme, and of the
   dock. projects/be3/guides/beui/components.md says when to use `Pane` and when `Frame`. Crates: beui-view,
   beui-core, beui-core-html, beui-components-styled, beui-dock, beui-dock-host, beui-demo.
3. **The dock's layout.** The dock, its windows and the desktop's bar are laid out as above, still solid.
   Done when: paintings of the app window with split panels, one of them locked, of a floating window focused and
   not, and of the desktop with its bar, in every theme; one test lays the same dock out as the home window and as a
   floating one and finds the same rows, grips included, but for the close button and the rounded corners. Depends on:
   step 2. Crates: beui-dock-host, beui-dock, be-app-desktop.
4. **Panes reach the layer list.** The window's offer and report in beui-core, `ScreenRequest.glass`
   and `FrameReport.glass`, `Surface::Glass`, and damage that widens. The host still offers none. Done
   when: a test in be-sdk-root offers glass and finds an app's panes on its window's and popup's
   layers and on a joined dock's bars, none on any other placed child's, and the frame's own panes on a resize; an in-window overlay
   paints solid; an `AboveEmbeds` mark wholly over a child reports a pane listed over that child and under the next, with
   children of different kinds and one not shown among them; `Behind` paints only without glass; the home window's
   plain colour is filled under its glass; a program or app in a window is listed over that window's glass; tests of `changed_area` cover damage under
   one and two layers of glass, and under glass that lies close.
   projects/be3/guides/apps/framework.md and projects/be3/guides/apps/runtime.md describe both fields. Depends on: step 2. Runs in turn
   with projects/be3/plans/a_smaller_app_protocol.md, whose steps rewrite be-sdk-api. Crates: beui-core, beui-view,
   be-sdk-api, be-sdk, be-sdk-beui-platform-api, be-sdk-beui-platform, be-sdk-beui, be-sdk-app-host, be-sdk-root,
   be-lib-layers, be-host (`changed_area`), and every match on `Surface`.
5. **The glass, and the setting.** be-lib-glass, the compositor drawing with it, and the `glass`
   setting with its row in the settings editor. A painting of the window lists each pane as its data
   (rect, radii, tint, frost), so host tests stay exact. Done when: be-lib-glass's tests
   draw a few scenes through lavapipe and compare them with kept images within a tolerance (one pane
   at two places on the screen, frost, glass over glass, a bar lying close over a page's text in a light and a dark theme, content clipped at the bevel, exact
   content colours, a child's content clipped as its placer's is); a host test shows that a change under a pane redraws the
   pane and no more than its reach; and the setting turns glass off with no layout. A
   decision file records that the host blurs and refracts for glass, and
   projects/be3/plans/host_as_platform_adapter.md's "Nothing in the host blurs" goes. Record here, from
   lavapipe, the cost of a frame with a window moving against the same frame with glass off.
   Depends on: steps 1, 3 and 4. Crates: be-lib-glass, be-host, be-wasm-root-api,
   be-wasm-root-host, be-root, be-sdk-root, beui-root-painting (whose `compose` builds the window's painting),
   beui-paint-format, be-block, be-app-settings.
6. **Wallpaper.** `ChildLayer::Behind`, the display setting naming an image block with its row in the
   settings editor, and the desktop app placing it on each display. Done when: a test in be-sdk-root lists a
   child behind before its placer's other children, and before its glass once step 4 has landed;
   paintings of the desktop with a wallpaper, on one display and on two of different shapes, and with the
   setting naming a block that is gone. projects/be3/guides/apps/children.md describes `Behind`. Depends on: none; it looks right
   without glass too. Crates: be-sdk-api, be-sdk-beui, be-sdk-root, be-app-desktop, be-block, be-app-settings.
7. **The phone's bars over the page.** Still solid: the stacked dock laid out as above, the page's child over the
   whole body with its insets, `in_title` bars and the files' controls as one, the chat's message box as a `DockBar`,
   and every `Beside` bar drawn over the page while the dock is stacked. Apps report the scrims under their overlays
   (`FrameReport.scrims`), but nothing on the root's side reads them: the root lists each as a fill over the
   view and its children, under the overlay's own view.
   Done when: paintings in every theme of a page at rest at its top and bottom and scrolled half way, of the files, of a canvas, of a
   sheet, and of the format bar over the keyboard; a test finds an app that takes no insets laid out clear
   of the bars, and one that focusing a field or finding text under a bar scrolls it clear. projects/be3/guides/apps/editor.md
   (Phones) and projects/be3/guides/beui/docking.md (Modes) describe it. Depends on: step 2;
   projects/be3/plans/beui_insets.md steps 3 and 5. Crates: be-sdk-api, be-sdk-app-host, be-sdk-root, be-sdk-beui-platform-api,
   be-sdk-beui-platform, be-sdk-beui, beui-dock-host, beui-dock, beui-components-unstyled, beui-components-styled, be-app-workspace,
   beui-dock-state, be-app-chat, be-app-file-tree, be-app-text, be-app-infinite-canvas.
8. **Glass on the phone.** The dock marks the stacked bar as over the children (`AboveEmbeds`), the
   root offers glass to a phone's shell, bars and sheets, and Android's host says it can draw it. Done when: a host test at a
   phone's size finds the stacked bar's and the format bar's panes over the page and a sheet's over both; scrolling
   the page redraws the page and the bars within their reach, and lays neither bar out; lavapipe images of a page scrolled under both bars
   in the light, dark and OLED themes; and the Android build compiles with it. Record here, from lavapipe, a frame of scrolling
   against the same with glass off. Depends on: steps 5 and 7. Crates: beui-dock-host, be-sdk-root, be-host.
9. **Glass in Space.** The host composites an offscreen window with its lowest glass layer left out and hands back
   that layer's panes with the texture. Any glass above it in the same window is drawn into the
   texture as from the front, since a window's layers are not drawn apart in 3D
   (projects/be3/plans/space_in_a_guest.md); floating windows and popups are windows of their own there. Space draws each panel's glass with be-lib-glass at the panel's
   pose, once per eye, over what is behind it in that eye's picture. Panels stay flat where
   they have glass, and a panel shown as a composition layer has none under it that the eye buffer
   does not draw. Done when: paintings and lavapipe images from the simulator show a panel from the front, the side and
   behind, and a second panel seen through its edge. Measure one eye against two and record it here
   against a 90 Hz frame. Depends on: step 5; projects/be3/plans/space_in_a_guest.md step 1. Crates: be-host,
   be-wasm-root-api, be-lib-glass, the Space guest.
