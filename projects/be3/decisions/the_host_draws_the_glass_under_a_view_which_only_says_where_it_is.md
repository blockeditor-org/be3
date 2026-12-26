# The host draws the glass under a view, which only says where it is

Window frames, tabs and menus can be glass: what lies behind bends through their edges and blurs
behind frosted parts. A view paints its text and content as always, on a surface left empty where
the glass is, and lists the pieces (`EffectPane`: a rectangle, its corners, its
parameters, and the plain colour shown where the effect is not drawn). The root lists
them as a layer of their own (be-lib-layers' `Layer::effect`) under what they hold, and be-host draws
it with be-lib-glass over the picture of everything beneath. The rest of the host still neither blurs
nor bends anything.

Nothing between the styled components and be-lib-glass knows of glass. beui's core, the layer list and
the root's protocol carry an effect by its name, with parameters as bytes, and the host says which names
it draws. What glass looks like is be-lib-glass-look's, which only those who ask for glass, decide whether
to have it, or draw it use.

A pane's look is concrete values the styled components' `Material`s give. How thick glass is, how its edges are
cut and lit and how far it lies from what is behind it are constants of be-lib-glass, so all glass is
one glass.

## Why

- Only the host holds the pixels of every window, so only it can show one through another. An app
  that read back what is behind it would need those pixels, a frame late.
- What a piece shows changes with whatever moves behind it, which its view never hears of.
- Text stays pixels on a surface, sharp and unbent, and presses need no mapping.
- Without glass the list has no such layer, and the window is drawn in one pass as before.

- An effect is not beui's to define: with the look's fields in the core and the protocol, a view wanting
  any other effect would have had to change all of them.

## Rejected

- Effects an app brings itself, as a shader or a module its host runs on what is behind the app's window.
  Set aside, not refused: it fixes what such a module is given and how far it reaches, which one effect
  is too few to settle. An effect's name and bytes leave room for it.
- Handing an app what is behind it to draw with. Besides the pixels being another app's, it would wake the
  app whenever anything behind it moved.

- A flat imitation (a tint, a blur and drawn side walls) for slower hardware. It did not look good
  enough to be a third look beside glass and plain fills.
- Windows of paper, card, brushed or polished metal and glazed ceramic, all mocked up. Glass was the
  clear choice; the light on its polished edges is what was worth keeping of the metal.
- Shadows between windows. They did not add enough: lit edges tell windows apart.
- A film of colour over what shows through. It made frost look like paint. Its brightness is held to
  where text can be read instead, and its hue kept.
- Drawing the glass in the view's own surface with beui's filters. They see only what that surface
  holds.
- Layouts of their own for glass. A component is laid out the same with it or without, and none asks
  whether it is on.
