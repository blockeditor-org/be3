# Glass

Depends on: none at the plan level; see each step.

Windows, title bars, tabs, tool bars and popups can be slabs of refracting glass, after
github.com/pfgithub/glassui: what lies behind bends through their edges, blurs behind frosted parts and
shifts as a window moves. It is for the native desktop first (`be-host --desktop`) and for
Space later. Everywhere else, and wherever it is turned off, the same components paint solid
colours, as they do today.

**A view reports its glass panes, and what composites the view draws them under its surface.** Text and
content stay pixels on a surface that is transparent where the panes are. Only the host holds
every window's pixels, so only it can refract them.

## The mock-up

The look was settled in a browser mock-up drawn with WebGPU, over several rounds with the user. This plan
builds that look. In projects/be3/plans/glass/, all of it deleted when this plan is done:

- `look.jpg`: what it looks like. Top: dark, and light with a popover open. Bottom: from the side, as
  Space will see it, and close-ups with the glass made 24 points thick. Look at it first.
- `glass.wgsl`: the shader, ready to port. `trace` follows a ray through a window's pieces, `windowHit` and
  `pieceHit` meet them, `beneath`, `beyondClear` and `beyondFrost` read what is behind, `veil` holds
  every material's tint, `plain` picks the pixels one ray is enough for, and `plateVertex` with
  `plateFragment` draws the flat of plates.
- `glass.js`: what drives it. `render` turns windows in points into slabs, and `look` draws one eye's
  picture: the copy and its smaller levels, the scissors, what is drawn again and the picture kept of
  unchanged windows.

The whole mock-up, live, is https://claude.ai/artifact/QzP6cdNDW273TFK8J8MbNa ("Glass desktop mock-up").
It is private to the user, so it opens only for a session on their account: `list_files` and
`read_file` of the claude-artifacts tools read its files, `desktop.js` with the window layout among
them. Nothing below needs it.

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
- a solid `ColorRole` with an optional border, for when it is not glass.

A theme may give no glass at all: E-paper gives none.

`Pane material=…` is the styled component: a radius, a border and children as `Frame` has, and
hovered and pressed looks from the theme. `Frame` stays the plain fill. The dock's faces
(`beui-dock-host/src/styled.rs`: `DockChromeFace`, `tab_fill`, `bar_fill`, `bar_rule`, the title and
side bars) and `ToolPill` choose a `Material` where they now choose a `ColorRole`.

### How the desktop is laid out

In points, in every theme and with glass on or off:

- A window's title bar is the row of tabs along its top, 28 high, with no bar above it. Every other
  panel's tabs are a row the same height.
- A panel's shown tab and its body are one `Plate`: the tab reaches down into the body with no line
  between, in the content's background. Its other tabs are `Chrome` tiles, and the empty rest of the
  row is `Clear`. The window's grip (20 wide) is `Clear` at the row's left, its close button
  (34 wide) `Danger` at the right.
- Panels are parted by a 5 seam with no pane in it, so what is behind the window shows, bare,
  between two pieces of glass. In a window without glass it is filled with `Border`, or `Background` in the
  E-paper theme. The seam is what a splitter drags, with 3 more taken either side.
- Pieces in a row stand 1.5 apart. The window's outer corners have radius 9, a shown tab's top 7,
  another tab's top 4, and corners between pieces 2 or 3.
- The focused window's shown tab has a 2 high accent line at its top and an accent icon. Focus changes no
  glass.
- The desktop's three bars (projects/be3/guides/desktop/shell.md, The bars) stay three movable dock bars. The
  band they share is 38 high and 8 from the display's edges, and reads as one slab: `Chrome` tiles (the focused
  window's chip and an open popup's button `Active`, a hidden window's `Faint`) with `Clear` between.
- A popover is one `Panel` of radius 12, and controls in it are ordinary solid ones.

### The base primitive (beui-view, beui-core)

The base `Frame` takes one more prop, `glass`: concrete values of a tint, a frost and an edge colour. It
is no new base node (projects/be3/decisions/beui_base_layer_kept_small.md). A `Frame` with it either

- reports its rect, corner radii and look to its window's output and paints no fill or outline, or
- paints its fill and outline as any `Frame`.

It is glass only when its window is offered glass and it is in the document's bottom layer or in
a layer that escaped its window (`escape.rs`). An overlay drawn in the same surface as what it
covers paints solid, since the glass would lie under that surface and could not show it: a floated
or revealed hidden tool bar of the desktop's is solid for that reason until it has a view of its own. The offer
is a signal of the window's, as `opens_windows` is, so turning glass on or off repaints and lays
nothing out. The HTML core and standalone programs offer none.

A window with a glass pane clears to nothing and so reports no `backdrop` (`shows_through`).

### The app protocol (be-sdk-api)

- `ScreenRequest.glass`: whether the host draws glass under this view. The root says so for
  windows, anchored views and the shell's own view, on hosts that can draw it. It never does for a
  child placed in another editor's content, which may be zoomed, turned or shown as a picture.
- `FrameReport.glass`: the view's panes, bottom first, each a rect, four corner radii, a tint (a
  colour with alpha), a frost amount and an edge colour. It names nothing of beui's, and any framework can fill it.

The panes shown are those of the frame whose texture is shown, as `floating_painted` must be, so
glass and content never part during a resize.

### The layer list (be-lib-layers)

Glass is a layer of its own: `Surface::Glass` shows no surface, only its panes (`Layer.glass`), as
`Surface::Fill` shows only a fill, with an id hashed from the layer it is under (`LayerId::glass_of`,
as `fill_of`) and no input. be-sdk-root lists it from the view's report before the first of the
view's children that lie below it, not just before the view's own layer: children lie under their
placer (projects/be3/decisions/a_child_lies_under_its_placer_unless_it_takes_its_frame_or_is_placed_above.md),
so a plate drawn later would cover the program in the window. The order is glass, children, the
view, children above it (and the wallpaper before the glass; Wallpaper, below). Panes are in the view's surface's pixels, as `clip` is.

Glass shows what is under it from past its own edges, so what changed must widen: damage under a
glass layer, within its reach, damages it, from the bottom layer up, so glass over glass is covered. The
reach is a fifth of the display's height, as in the mock-up, handed to what widens. The host finds what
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
plane the lowest picture is on. Space gives slabs as its panels hang.

It must also run in a wasm guest on be3:gpu, since Space will be one.

What the mock-up settled:

| | |
|---|---|
| Slab | 10 points thick; refractive index 1.52; bevel 16% of half the thickness |
| Eye | over the display's middle, seeing the display at 1.2 times its height away |
| Rays | intersect flat faces exactly; march only bevels and rounded corners |
| Front face | sized for its depth so it shows exactly on the layer's own rect, so content is one texel a pixel and presses need no mapping |
| Plates | draw their flat inside as a plain quad, not through the ray tracer, which is most of the area |
| Edge colour | light is absorbed along its way through (`exp(-(0.70, 0.19, 0.035) · 1.34 · length)`, longer at bevels), which makes the blue |
| Frost | 12 blurred taps, spread 0.085 of the distance behind the glass, 0.16 for panels |
| Samples | one ray where `plain` says so; at bevels and edges 8, or 4 from 1.5 pixels a point |
| Clear glass in a dark theme | tinted dark too (about 78% cover), or bright wallpapers glare through |
| Copies and blurs | limited to the damaged area; moving a window redraws only it and the glass that can see it |

### Wallpaper

Glass over a plain colour shows little. The wallpaper is an image block, which a display setting names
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
the offer. Automatic is on under `--desktop` with a
hardware GPU, and off for software rendering and E-paper displays. A host that cannot
draw glass (the web, where layers are canvases placed by CSS) offers it no view, whatever the
setting says.

### What went wrong in the mock-up

- Drawing every window again on each move was too slow, and so was drawing whole windows: keep one
  picture of the lowest unchanged ones, and copy, blur and draw only inside the damage.
- Waiting for the GPU to finish before starting the next frame made drags stutter although each frame
  took under 5 ms. Pace by the display.
- A reflection over content turned OLED black grey, so content has none.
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
   Done when: paintings of a window with split panels, of a floating window focused and not, and of the
   desktop with its bar, in every theme. The workspace's dock shares these faces and gets the same rows. Depends on:
   step 2. Crates: beui-dock-host, beui-dock, be-app-desktop.
4. **Panes reach the layer list.** The window's offer and report in beui-core, `ScreenRequest.glass`
   and `FrameReport.glass`, `Surface::Glass`, and damage that widens. The host still offers none. Done
   when: a test in be-sdk-root offers glass and finds an app's panes on its window's and popup's
   layers, none on a placed child's, and the frame's own panes on a resize; an in-window overlay
   paints solid; a program or app in a window is listed over that window's glass; tests of `changed_area` cover damage under
   one and two layers of glass.
   projects/be3/guides/apps/framework.md and projects/be3/guides/apps/runtime.md describe both fields. Depends on: step 2. Runs in turn
   with projects/be3/plans/a_smaller_app_protocol.md, whose steps rewrite be-sdk-api. Crates: beui-core, beui-view,
   be-sdk-api, be-sdk, be-sdk-beui-platform-api, be-sdk-beui-platform, be-sdk-beui, be-sdk-app-host, be-sdk-root,
   be-lib-layers, be-host (`changed_area`), and every match on `Surface`.
5. **The glass, and the setting.** be-lib-glass, the compositor drawing with it, and the `glass`
   setting with its row in the settings editor. A painting of the window lists each pane as its data
   (rect, radii, tint, frost), so host tests stay exact. Done when: be-lib-glass's tests
   draw a few scenes through lavapipe and compare them with kept images within a tolerance (one pane
   at two places on the screen, frost, glass over glass, content clipped at the bevel, exact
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
7. **Glass in Space.** The host composites an offscreen window with its lowest glass layer left out and hands back
   that layer's panes with the texture. Any glass above it in the same window is drawn into the
   texture as from the front, since a window's layers are not drawn apart in 3D
   (projects/be3/plans/space_in_a_guest.md); floating windows and popups are windows of their own there. Space draws each panel's glass with be-lib-glass at the panel's
   pose, once per eye, over what is behind it in that eye's picture. Panels stay flat where
   they have glass, and a panel shown as a composition layer has none under it that the eye buffer
   does not draw. Done when: paintings and lavapipe images from the simulator show a panel from the front, the side and
   behind, and a second panel seen through its edge. Measure one eye against two and record it here
   against a 90 Hz frame. Depends on: step 5; projects/be3/plans/space_in_a_guest.md step 1. Crates: be-host,
   be-wasm-root-api, be-lib-glass, the Space guest.
