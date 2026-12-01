# Code outside beui depends only on the styled layer

Crates outside beui's own crates import nothing from `unstyled::` or `primitives::`, and do not write `Extent::px` (be-tool-fix-rust-source enforces the `primitives::` path and `Extent::px`; it does not yet check `unstyled::`, and styled re-exports the drawing and input primitives, both of which `plans/beui_styled_semantic.md` closes). Styled re-exports the behaviour-only pieces that carry no look (`BackSlide`, `use_drop_site`, `place_on`, `slots_in`, `Floating`, `Pressable`, `MenuItem`, `TreeItem`, `TextAreaState`, `PanZoom`, ...), `beui::dock` has no unstyled layer and re-exports the dock's model types (`beui-dock-state`), and `dock_host::styled` re-exports `DockHostLayout`, `DockApi`, `DockSnap` and `DockWindowActions`. Left on purpose: logic-grid's hotbar slot face and deterministic-game's board (app canvases with their own drawing), and beui-demo's two custom button faces on `unstyled::Button`, kept as samples of building a face on the unstyled layer.

Code that draws its own content (a canvas, a map, a game board, a timeline) gets the primitives it
needs from one opt-in module, `beui::canvas` (`Drawing`, `Canvas`, `CanvasItem`, `PanZoom`,
`Interactive`, a plain `Frame`), not through `styled::*`. A native or terminal port of the styled
layer would host that as one custom view, as an `NSView` or an Android `View` is hosted
(decisions/beui_styled_api_is_semantic.md).

## Why

A crate that needs a face of its own is a sign of a missing styled component. Auditing each import produced styled components such as `SwatchButton`, `TileButton`, `ToolPill`, `Banner`, and `MenuButton`'s `leading` slot, replacing private faces (database's `ControlFace`, be-sdk-beui's `BottomDock` and infinite-canvas's `ZoomPill`).
