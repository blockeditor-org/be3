# Several OS windows on the desktop

Depends on: none.

Set aside until the user picks it up.

The winit platform creates one OS window (`projects/be3/crates/beui-platform-winit/src/lib.rs`), and the runner
defaults to `WindowHosting::None`, so every beui `Window` is an overlay inside it: popups and
dialogs that would escape their window, and dock tabs floated out. Only DRM (`Placed`), Space and
the headless tests (`Any`) open several. The vocabulary already has what several windows need
(`WindowId` on every event, `WindowRequest::Open` with a `WindowRole`, `WindowReport` per window;
projects/be3/guides/beui/docking.md, Windows and window hosts).

What it takes: winit opens one OS window per beui `Window` that asks for one (hosting `Any` on the
desktop), with a surface, reports, focus and raising per window, and popups placed relative to
their owner where the OS allows it (Wayland places them only through xdg-popup). Under
projects/be3/plans/beui_platforms_stand_alone.md this is the platform's part of the contract, with no change
to the contract itself.
