# Behaviour lives in unstyled components; the core gives mechanisms; styled components only choose the look

Focus, keys, pointer, touch, timers, animation driven by state and accessibility nodes belong to an unstyled component; the styled component chooses fills, tokens and layout from its handle. This is why `unstyled::Modal`, `Dialog`/`DialogBody`, `Toasts`, `Progress` (indeterminate sweep), `Table`, `ColorInput`, `ToolbarActions`, `Banner`, tree row menus (`CollectionEntryMenuButton`) and the text input's clear and copy callbacks exist, and why `unstyled::Button`/`Toggle` decide when an icon-only button's tooltip shows (the handle's `tooltip` is empty otherwise) while the styled face draws the `Tooltip` bubble.

The same split holds below unstyled. A core gives mechanisms: layout, paint, hit testing, raw
input (pointer, wheel, keys, text, input method), pointer capture and who owns a finger
(projects/be3/decisions/beui_touch_claims_are_core_arbitration.md), focus, stacking order and inertness,
accessibility. Policy built on them is unstyled's:

- Recognising gestures: taps, click counts, drag thresholds, long press, repeat, secondary and
  middle presses, finger counts, wheel latching, flings, and the keyboard carry of a drag.
- Layers: what dismisses a popup, where Escape and back go, what a modal policy blocks. The core
  reports a press outside, Escape and back, and applies the inertness and focus containment
  unstyled asks for.
- Selecting text natively (a composition over `Interactive`); on the HTML core, the browser's
  own selection, picked by unstyled.

Where a backend's own element serves better (a real `<button>`, link or `<form>`, the browser's
scroller, the browser's text selection), unstyled switches on `CORE` at that component. The core
never makes that choice itself: no core turns an `Interactive` into a button.

Input policy moved out of the cores in steps
(projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md,
projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md,
projects/be3/decisions/beui_wheel_latch_is_unstyled_scrolls.md); the layer policy (dismissal, presence,
scrims, windows, selection) lives in unstyled too. That left `Interactive` with 40 props, not the 25 once
estimated: no recogniser is among them, and the rest are the focus, keys, text, input method,
hit areas, cursor and forwarding to embedded editors it was always to keep.

## Why

An audit found styled components building their own behaviour, the same logic repeated in several faces (the icon-only tooltip rule was in `MenuButton`, `Popover`, `ToggleButton` and `IconButton`), and pieces other crates could not reach (`DialogSurface` was `pub(crate)`, so be-host could not place a dialog in a given rectangle). With the behaviour unstyled, any beui user can build their own face on it.

The cores are then small (two bodies of mechanism, and the native one is most of beui's code
today because gesture recognition and layer policy are in it and in the HTML core twice), and the
interesting behaviour is written once, where a brand's own face can reach it.
