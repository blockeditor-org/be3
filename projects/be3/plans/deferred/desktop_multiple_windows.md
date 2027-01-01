# Several OS windows on the desktop

Depends on: none.

Set aside until the user picks it up.

The winit platform creates one OS window (`projects/be3/crates/beui-platform-winit/src/lib.rs`), and the runner
defaults to `WindowHosting::None`, so every beui `Window` is an overlay inside it: popups and
dialogs that would escape their window, and dock tabs floated out. Android opens top-level windows
on request (`TopLevels`, hosting `Placed`; projects/be3/guides/beui/platforms.md, Android), DRM one on each
display (`Placed`), and Space and the headless tests every one (`Any`). The vocabulary already has what several windows need
(`WindowId` on every event, `WindowRequest::Open` with a `WindowRole`, `WindowReport` per window;
projects/be3/guides/beui/docking.md, Windows and window hosts).

What it takes, in two parts, each the platform's side of the contract alone
(projects/be3/plans/beui_platforms_stand_alone.md):

- winit answers as Android does: it provides `TopLevels` and opens one OS window for each beui `Window` placed at
  `top_level_placement()`, with a surface, reports, focus and raising of its own. Popups and dialogs stay overlays
  in their window.
- Popups, dialogs and floated dock tabs escape their window too (hosting `Any`), placed relative to their owner where
  the OS allows it (Wayland places them only through xdg-popup).
