# Code outside beui depends only on the styled layer

Crates outside beui's own crates import nothing from `unstyled::` or `primitives::`, and do not write `Extent::px`; be-tool-fix-rust-source checks all three. Styled re-exports the behaviour-only pieces that carry no look (`BackSlide`, `use_drop_site`, `place_on`, `slots_in`, `Floating`, `MenuItem`, `TreeItem`, `TextAreaState`, `gestures`, `drag_board`, `Anchored` and its `AnchoredStyle`, `ButtonHandle`, ...), `beui::dock` has no unstyled layer and re-exports the dock's model types (`beui-dock-state`), and `dock_host::styled` re-exports `DockHostLayout`, `DockApi`, `DockSnap`, `DockArea`, `holding_area` and `DockWindowActions`. Content of a crate's own is made pressable with styled `Pressable` (a ghost button's focus ring and fill around it), never a face on `unstyled::Button`. Left on purpose: beui-demo's custom button faces on `unstyled::Button` (two, and the Pressing page's sample), kept as samples of building a face on the unstyled layer; be-sdk-beui's child popover (`popover.rs`), an `unstyled::Popover` with no trigger whose surface shows only once the child app has drawn. Dates are no component: they live in `be-lib-datetime`, which has no GUI dependency, so be-tool-cli and be-sdk-ui-database use them without beui (`beui::datetime` is that crate) and the check has no exception for them. Its `Date`, `Time` and `DateTime` carry no clock; callers build one with `DateTime::from_unix(reactive::wall_clock().as_secs() as i64)`, the clock tests pin.

Code that draws its own content (a canvas, a map, a game board, a timeline) gets the primitives it
needs from one opt-in module, `beui::canvas` (`Drawing`, `Canvas`, `CanvasItem`, `PanZoom`,
`Interactive`, `Overlay`, `Portal`, ...), not through `styled::*`. be-tool-fix-rust-source lists the
crates and files that may use it (`CANVAS_USERS`), those that stand for a component styled lacks apart
from those that draw their own content. A native or terminal port of the styled
layer would host that as one custom view, as an `NSView` or an Android `View` is hosted
(projects/be3/decisions/beui_styled_api_is_semantic.md).

Styled keeps the primitives that only arrange or keep content and have a native equivalent
(`ListItem`, `GridCell`, `Break`, `TextChild`, `TextItem`, `Layers`, `VirtualList`, `KeepAlive`,
`Kept`). be-tool-fix-rust-source checks that it offers no others, and that nothing public declared in
it takes or carries a control's `hovered`, as a face does. It does not judge what styled re-exports from
unstyled beyond the names in `beui::canvas`: the handles an unstyled component gives its slots
(`ButtonHandle`, `AnchoredHandle`, ...) carry such state and are offered. The check is there rather than in a test of
beui-components-styled because the tool already parses every module of the crate, where a test would
need nightly's rustdoc JSON or a list kept by hand.

## Why

A crate that needs a face of its own is a sign of a missing styled component. Auditing each import produced styled components such as `SwatchButton`, `TileButton`, `ToolPill`, `Banner`, and `MenuButton`'s `leading` slot, replacing private faces (database's `ControlFace`, be-sdk-beui's `BottomDock` and infinite-canvas's `ZoomPill`).
