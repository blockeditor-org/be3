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

`Material` is a token beside `ColorRole`: `Plate` (what content lies on), `Clear` (seams and empty
title bar), `Chrome` (tabs and bar parts), `Active` (the selected or focused one), `Panel` (menus and
popovers) and `Danger` (close). Each theme gives each material a glass tint (a colour and how much of
it covers what is behind), whether it is frosted, and a solid `ColorRole` with an optional border. A
theme may give no glass at all: E-paper gives none.

`Pane material=…` is the styled component: a radius, a border and children as `Frame` has, and
hovered and pressed looks from the theme. `Frame` stays the plain fill. The dock's faces
(`beui-dock-host/src/styled.rs`: `DockChromeFace`, `tab_fill`, `bar_fill`, `bar_rule`, the title and
side bars) and `ToolPill` choose a `Material` where they now choose a `ColorRole`.

### The base primitive (beui-view, beui-core)

The base `Pane` takes concrete values: corner radii, tint, frost and the solid fill and outline. It
either

- reports its rect and look to its window's output and paints nothing, or
- paints the solid fill and outline.

It is glass only when its window is offered glass and it is in the document's bottom layer or in
a layer that escaped its window (`escape.rs`). An overlay drawn in the same surface as what it
covers paints solid, since the glass would lie under that surface and could not show it. The offer
is a signal of the window's, as `opens_windows` is, so turning glass on or off repaints and lays
nothing out. The HTML core and standalone programs offer none.

A window with a glass pane clears to nothing and so reports no `backdrop` (`shows_through`).

### The app protocol (be-sdk-api)

- `ScreenRequest.glass`: whether the host draws glass under this view. The root says so for
  windows, anchored views and the shell's own view, on hosts that can draw it. It never does for a
  child placed in another editor's content, which may be zoomed, turned or shown as a picture.
- `FrameReport.glass`: the view's panes, bottom first, each a rect, four corner radii, a tint (a
  colour with alpha) and a frost amount. It names nothing of beui's, and any framework can fill it.

The panes shown are those of the frame whose texture is shown, as `floating_painted` must be, so
glass and content never part during a resize.

### The layer list (be-lib-layers)

`Layer.glass` holds the same panes, in the surface's pixels as `clip` is. be-sdk-root fills it from the
view's report, on the layer of the view itself and not on the one its overlays show in.
`Layer::placed_as` compares it.

Glass shows what is under it from past its own edges, so `WindowLayers::damage` widens: damage under a
layer with glass, within that glass's reach, damages the glass, from the bottom layer up, so
glass over glass is covered. A layer's own glass reaches a bounded distance past its bounds, which
be-lib-layers states and the glass crate keeps to.

### The compositor (be-host)

`ShownLayers` and `Offscreen` (`be-host/src/root/window.rs`) become a compositor of their own: given
a window's layers and what each shows, it draws them into a texture it keeps, bottom first, and the
window's pass copies that. `Draw::prepare` is handed an encoder already, which `ShownLayers` does
not use, so the work fits there. `Offscreen::show` draws layers to a texture today and becomes the
same code.

Under a layer with glass it copies what is drawn so far, within the glass's reach, makes the blur's
smaller levels where a pane is frosted, draws the slab, then the layer's surface. Where that
surface lies over a pane it is clipped to the pane's flat face, and so are the children placed in it
(`LayerInput::placer`, a program window's among them), but not the views anchored to it. Without glass
in the list it keeps the single pass and the direct draw of today, so Off costs nothing.

### The glass crate (`be-lib-glass`)

Slabs, eyes, and the picture behind them, in; pixels out. It knows wgpu and be-lib-geometry, and
nothing of windows, layers, themes or apps. A slab is a pose in 3D, a size and its panes. Thickness,
bevel, refractive index and the distances between slabs are its constants, not a theme's or an
app's, so all glass is one glass. The compositor turns layers into slabs facing the screen, each a
fixed distance in front of the one below; Space gives slabs as its panels hang.

It must also run in a wasm guest on be3:gpu, since Space will be one.

What a prototype settled, as starting values:

| | |
|---|---|
| Slab | 10 points thick; refractive index 1.52; bevel 16% of half the thickness |
| Eye | over the display's middle, seeing the display at 1.2 times its height away |
| Rays | intersect flat faces exactly; march only bevels and rounded corners |
| Front face | sized for its depth so it shows exactly on the layer's own rect, so content is one texel a pixel and presses need no mapping |
| Plates | draw their flat inside as a plain quad, not through the ray tracer, which is most of the area |
| Clear glass in a dark theme | tinted dark too (about 78% cover), or bright wallpapers glare through |
| Copies and blurs | limited to the damaged area; moving a window redraws only it and the glass that can see it |

### Wallpaper

Glass over a plain colour shows little. The desktop app draws a wallpaper as the bottom of its own
view: ordinary content, which the glass sees like any other pixels.

### When it is on

A device's display setting, `glass`: Automatic, On or Off. Automatic is on under `--desktop` with a
hardware GPU, and off for software rendering and E-paper displays. A host that cannot
draw glass (the web, where layers are canvases placed by CSS) offers it no view, whatever the
setting says.

## Steps

1. **The compositor on its own.** Move `ShownLayers`, `Offscreen`'s drawing and what they need out of
   `window.rs` into one module that composites a layer list into a target, used by the
   window and by offscreen windows. It draws as today; the kept texture comes with step 4. Done when: no painting changes, and `the_root_window_redraws_only_the_layers_a_frame_changed` still
   holds. Crates: be-host.
2. **`Material` and `Pane`, solid.** The base primitive with its solid look on both cores, the styled
   component, each theme's materials, and the dock and `ToolPill` moved onto them.
   No glass is offered yet. Done when: paintings of beui-demo's page for it in every theme, and of the
   dock. projects/be3/guides/beui/components.md says when to use `Pane` and when `Frame`. Crates: beui-view,
   beui-core, beui-core-html, beui-components-styled, beui-dock, beui-dock-host, beui-demo.
3. **Panes reach the layer list.** The window's offer and report in beui-core, `ScreenRequest.glass`
   and `FrameReport.glass`, `Layer.glass`, and damage that widens. The host still offers none. Done
   when: a test in be-sdk-root offers glass and finds an app's panes on its window's and popup's
   layers, none on a placed child's, and the frame's own panes on a resize; an in-window overlay
   paints solid; tests in be-lib-layers cover damage under one and two layers of glass.
   projects/be3/guides/apps/framework.md and projects/be3/guides/apps/runtime.md describe both fields. Depends on: step 2. Runs in turn
   with projects/be3/plans/a_smaller_app_protocol.md, whose steps rewrite be-sdk-api. Crates: beui-core,
   be-sdk-api, be-sdk-beui-platform, be-sdk-beui, be-sdk-app-host, be-sdk-root, be-lib-layers.
4. **The glass, and the setting.** be-lib-glass, the compositor drawing with it, and the `glass`
   setting with its row in the settings editor. A painting of the window lists each pane as its data
   (rect, radii, tint, frost), so host tests stay exact. Done when: be-lib-glass's tests
   draw a few scenes through lavapipe and compare them with kept images within a tolerance (one pane
   at two places on the screen, frost, glass over glass, content clipped at the bevel, exact
   content colours, a child's content clipped as its placer's is); a host test shows that a change under a pane redraws the
   pane and no more than its reach; and the setting turns glass off with no layout. A
   decision file records that the host blurs and refracts for glass, and
   projects/be3/plans/host_as_platform_adapter.md's "Nothing in the host blurs" goes. Record here, from
   lavapipe, the cost of a frame with a window moving against the same frame with glass off.
   Depends on: steps 1 and 3. Crates: be-lib-glass, be-host, beui-paint-format, be-block, be-app-settings.
5. **Wallpaper.** The desktop app draws an image, or the theme's background with none chosen, behind
   its windows, chosen in settings and scaled to cover each display. Done when: paintings of
   the desktop with one, on one display and on two. Depends on: none. Crates: be-app-desktop, be-block,
   be-app-settings.
6. **Glass in Space.** The host composites an offscreen window with its glass left out and hands back
   its panes with the texture. Space draws each panel's glass with be-lib-glass at the panel's
   pose, once per eye, over what is behind it in that eye's picture. Panels stay flat where
   they have glass, and a panel shown as a composition layer has none under it that the eye buffer
   does not draw. Done when: paintings and lavapipe images from the simulator show a panel from the front, the side and
   behind, and a second panel seen through its edge. Measure one eye against two and record it here
   against a 90 Hz frame. Depends on: step 4; projects/be3/plans/space_in_a_guest.md step 1. Crates: be-host,
   be-wasm-root-api, be-lib-glass, the Space guest.
