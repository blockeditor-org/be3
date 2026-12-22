//! A test fixture: the root be-host is to run is be-root
//! (projects/be3/decisions/the_real_root_is_its_own_crate_not_the_testing_root.md).
//! A root guest built on be-sdk-root, which be-wasm-root-host's tests and the host test
//! `a_test_root_shows_the_editor_it_embeds` run
//! (projects/be3/plans/host_as_platform_adapter.md, The root guest). On its first frame it asks its host
//! for its fonts, spawns the triangle as a staged app (`APP`) and opens its editor with one
//! screen (`SCREEN`), painted at `RASTER` pixels per point; each frame it asks the app for a
//! frame when one is due, races that against the frame's deadline, and shows its own surface with
//! the triangle's screen over it at `ORIGIN`, by handle, once the app painted it, and
//! `LATE_LAYER` when the deadline came first.
//! Its own surface (`ROOT_SURFACE`) it fills with `ROOT_COLOR` through `be3:gpu`; over it, the
//! strip `TEXT_SURFACE` it draws with beui (be-sdk-beui-root): `TEXT` in the host's fonts, and
//! `LATER_TEXT` in its place from `LATER` on.
//! It tells the app the fonts its host gave. Over everything it shows its host's notices
//! (`be3:root`'s `host.notices`) as toasts, drawn with beui on `TOAST_SURFACE` at the window's
//! top right and shown by `TOAST_LAYER` while any show, hit only where they are and never
//! taking the focus: it copies a notice's report and opens its link with its host (`host.copy`,
//! `host.open-page`) and tells its host a notice is gone (`dismiss-notice`).
//! F2 (`OPENS_DIALOG`), which the root always intercepts, opens a dialog of its own: a scrim
//! (`SCRIM_LAYER`, its own surface filled with `SCRIM_COLOR`) over everything but its toasts,
//! hit nowhere and capturing presses for the root's own layer, and over it the dialog
//! (`DIALOG_LAYER`), drawn with beui on `DIALOG_SURFACE`: a title, a name field it focuses and
//! Cancel and Rename. Once drawn, the dialog takes the focus, and the root hands its host the
//! field's input method area; it closes on a press on the scrim, on Escape (its document's while
//! it has the focus, the root's, which intercepts it, while it is open and the focus is elsewhere),
//! or on its own actions, and gives the focus back to the layer that
//! had it. Rename shows the name in the strip of text in place of `TEXT`. Its documents copy to
//! and paste from their host's clipboard (`be3:root`'s `host.copy` and `host.paste`).
//! F3 (`OPENS_STATISTICS`), which it always intercepts too, opens and closes a debug panel
//! (`STATISTICS_LAYER`, drawn with beui on `STATISTICS_SURFACE`) of its host's statistics: it
//! watches them while the panel is open (`be3:root`'s `host.watch-statistics`) and shows each
//! change of them (`host.statistics`) as lines of text, never taking the focus.
//! It shows its host's screen lock (`host.lock`): while the session is locked, a lock screen
//! (`LOCK_LAYER`, drawn with beui on `LOCK_SURFACE`) over everything, toasts hidden, which takes
//! the focus for its password field and gives it back once unlocked; it intercepts none of its
//! own keys then, only the F5 test fixture (`UNLOCKS_TWICE`). F7 (`DESCRIBES_AN_INVALID_TREE`)
//! makes it describe its window in an update to its tree that is not one, which stops it.
//! Otherwise, while its host asks, its tree is a window listing as labels the markers it said
//! through its host (`CORE_SHOWS`, `SESSION_SHOWN` and the rest, also opened as pages), which a
//! host test waits on.
//! Its field hands what was typed to the host to check (`host.unlock`), cleared as it does, and
//! shows why the host refused it. F4 (`LOCKS_SESSION`) asks the host to lock the session.
//! F10 (`PICKS_FILE`) and F12 (`SAVES_FILE`) ask the host's file dialogs for the triangle, as an
//! editor's are asked for, and say how they were answered (`PICKED`, `SAVED`).
//! A frame at `CLOSES` lets go of the app, which stops it. The window's input is routed by the
//! library over the layers it drew last; what lands on `TEXT_SURFACE` its beui document hears,
//! and what lands on its own surface beside the strip nothing does.
//!
//! The triangle needs no block content (its `connect` reads nothing), so the root serves it no
//! block store.
//!
//! Only the guest (`guest`, wasm32 alone) needs more than the constants below, which the tests
//! that run it read natively.

use be_lib_layers::LayerId;
use be_lib_ui_types::Key;
use be_sdk_api::ScreenId;

/// Its module, by the path its host ships it at.
pub const ENTRY: &str = "root_testing.wasm";

/// The staged app it spawns: the triangle's, by its manifest's id.
pub const APP: &str = "be3.triangle";

/// The triangle's entry point, as its manifest names it.
pub const APP_ENTRY: &str = "triangle.wasm";

/// The one screen the root asks of the editor.
pub const SCREEN: ScreenId = ScreenId(1);

/// The screen's size, in points.
pub const SCREEN_SIZE: (u32, u32) = (320, 200);

/// The pixels per point the screen is laid out and painted at.
pub const RASTER: u32 = 2;

/// Where the screen's top left sits in the window.
pub const ORIGIN: (f32, f32) = (40.0, 20.0);

/// The window's size, in points.
pub const SIZE: (u32, u32) = (400, 240);

/// The root's own surface, under the screen.
pub const ROOT_LAYER: LayerId = LayerId(0);

/// The id of the root's own surface, which `ROOT_LAYER` shows: it fills the window, a pixel to
/// a point.
pub const ROOT_SURFACE: u32 = 0;

/// What the root fills its own surface with, sRGB-encoded: a dull purple, unlike any window's
/// background or the triangle's colours.
pub const ROOT_COLOR: [f64; 4] = [0.3, 0.1, 0.4, 1.0];

/// Shown over the rest when the frame's deadline passed before the app answered.
pub const LATE_LAYER: LayerId = LayerId(1);

/// A frame at this time lets go of the app, which stops it, and shows the root's surface alone.
pub const CLOSES: u64 = u64::MAX;

/// A frame at this time makes the root's own surface `RESIZED` without presenting it again, and
/// configures `UNPRESENTED_SURFACE`, which it never presents, and shows the root's surface
/// alone, the app kept.
pub const RESIZES: u64 = u64::MAX - 1;

/// The size a `RESIZES` frame gives the root's own surface, in pixels.
pub const RESIZED: (u32, u32) = (200, 120);

/// A surface of the root's own that a `RESIZES` frame configures and never presents.
pub const UNPRESENTED_SURFACE: u32 = 2;

/// The layer showing `TEXT_SURFACE`, over the root's own surface.
pub const TEXT_LAYER: LayerId = LayerId(2);

/// A surface of the root's own that beui draws: the strip above the triangle's screen, at the
/// window's top left, clear but for its line of text, in the host's fonts.
pub const TEXT_SURFACE: u32 = 3;

/// `TEXT_SURFACE`'s size, a pixel to a point: as wide as the root's surface and as tall as the
/// strip above the screen.
pub const TEXT_STRIP: (u32, u32) = (400, 20);

/// The line of text `TEXT_SURFACE` shows.
pub const TEXT: &str = "The root draws this line with beui";

/// How long after its first frame, by its host's frame clock, the root's text shows
/// `LATER_TEXT` in place of `TEXT`: a timer of its own, which only a frame drawn when it is due
/// shows. An hour, so a host test, whose clock runs from the host's start until the test stops
/// it, never reaches it.
pub const LATER: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// What `TEXT_SURFACE` shows from `LATER` on: ending in a character the host's fonts lack
/// (`LATER_MISSING`), which the root asks its host for (`host.fallbacks`).
pub const LATER_TEXT: &str = "The root draws this line with beui, and redraws it on time \u{1F331}";

/// The character of `LATER_TEXT` no font the tests' hosts give their roots draws.
pub const LATER_MISSING: char = '\u{1F331}';

/// The layer showing `TOAST_SURFACE`, over everything else, while a toast shows.
pub const TOAST_LAYER: LayerId = LayerId(3);

/// A surface of the root's own that beui draws its host's notices on, as toasts at its top
/// right: clear but for them.
pub const TOAST_SURFACE: u32 = 4;

/// `TOAST_SURFACE`'s size, a pixel to a point, at the window's top left: as tall as the root's
/// surface, and wider, so a toast and its margins fit.
pub const TOAST_AREA: (u32, u32) = (480, 240);

/// The key that opens the root's dialog, pressed with no modifiers: the root intercepts it
/// wherever the focus is.
pub const OPENS_DIALOG: Key = Key::F2;

/// The layer showing `SCRIM_SURFACE` while the dialog is open: over everything but the toasts,
/// hit nowhere and capturing every press that misses the dialog for `ROOT_LAYER`, its placer,
/// which closes the dialog.
pub const SCRIM_LAYER: LayerId = LayerId(4);

/// A surface of the root's own the size of the window, filled with `SCRIM_COLOR`.
pub const SCRIM_SURFACE: u32 = 5;

/// What the scrim is filled with: black, half covering what lies under it.
pub const SCRIM_COLOR: [f64; 4] = [0.0, 0.0, 0.0, 0.5];

/// The layer showing `DIALOG_SURFACE` while the dialog is open, over its scrim.
pub const DIALOG_LAYER: LayerId = LayerId(5);

/// A surface of the root's own that beui draws its dialog on, filling it, a pixel to a point.
pub const DIALOG_SURFACE: u32 = 6;

/// `DIALOG_SURFACE`'s size, a pixel to a point: as tall as its title, field and actions need.
pub const DIALOG_SIZE: (u32, u32) = (320, 152);

/// Where the dialog's top left sits in the window: centred in it.
pub const DIALOG_ORIGIN: (f32, f32) = (
    (SIZE.0 - DIALOG_SIZE.0) as f32 / 2.0,
    (SIZE.1 - DIALOG_SIZE.1) as f32 / 2.0,
);

/// The dialog's title.
pub const DIALOG_TITLE: &str = "Rename";

/// The key that opens the root's statistics panel, and closes it again, pressed with no
/// modifiers: the root intercepts it wherever the focus is.
pub const OPENS_STATISTICS: Key = Key::F3;

/// The layer showing `STATISTICS_SURFACE` while the panel is open: over everything but the
/// dialog and the toasts, taking presses (it scrolls) but never the focus.
pub const STATISTICS_LAYER: LayerId = LayerId(6);

/// A surface of the root's own that beui draws the host's statistics on, as its debug panels
/// show them: its performance and memory rows.
pub const STATISTICS_SURFACE: u32 = 7;

/// `STATISTICS_SURFACE`'s size, a pixel to a point, at the window's top right.
pub const STATISTICS_AREA: (u32, u32) = (320, 240);

/// Where the panel's top left sits in the window: at its right edge.
pub const STATISTICS_ORIGIN: (f32, f32) = ((SIZE.0 - STATISTICS_AREA.0) as f32, 0.0);

/// The panel's title.
pub const STATISTICS_TITLE: &str = "Performance";

/// The key that asks the host to lock the session (`be3:root`'s `host.lock-session`), pressed
/// with no modifiers: the root intercepts it wherever the focus is, but not while the session is
/// locked.
pub const LOCKS_SESSION: Key = Key::F4;

/// A key that makes the root hand its host `STRAY_PASSWORD` twice at once (`host.unlock`),
/// whatever the lock says, as a root gone wrong might: what the tests check the host's guards
/// against. The root intercepts it always, while locked too.
pub const UNLOCKS_TWICE: Key = Key::F5;

/// What `UNLOCKS_TWICE` hands over.
pub const STRAY_PASSWORD: &str = "stray";

/// The layer showing `LOCK_SURFACE` while the session is locked: over everything, toasts too,
/// which it hides, taking every press and the focus.
pub const LOCK_LAYER: LayerId = LayerId(7);

/// A surface of the root's own the size of the window that beui draws its lock screen on.
pub const LOCK_SURFACE: u32 = 8;

/// The key that makes the root spawn the block stack's instance (`be_wasm_stack_api::STAGED_APP`) with its grants
/// and start it, which it holds from then on, add a local account through it (`STACK_ACCOUNT`)
/// and open the account's organization, whose block stack the instance then runs: intercepted
/// wherever the focus is.
pub const STARTS_STACK: Key = Key::F6;

/// A key that makes the root describe its window, on its next frame, in an update to its tree
/// that is not one (it lists a child twice), as a root gone wrong might: the host stops the root
/// for it. Intercepted wherever the focus is.
pub const DESCRIBES_AN_INVALID_TREE: Key = Key::F7;

/// The key that makes the root reach the stack through an instance spawned in place of the one
/// it started, of a module that is not staged, so it is gone at once: the host's writes to its
/// settings are refused from then on, not lost (`SETTINGS_REFUSED`).
pub const LOSES_STACK: Key = Key::F8;

/// The key that makes the root reach the stack through a live instance spawned in place of the
/// one it reaches, started as `STARTS_STACK` starts it: the one before is let go of, and the
/// root opens `STACK_LET_GO` through its host once nothing keeps it alive.
pub const RESPAWNS_STACK: Key = Key::F9;

/// The key that makes the root ask its host to pick a file for the triangle's instance
/// (`host.pick-file`), as an editor's file dialog is asked for, and say what was picked
/// (`PICKED`): intercepted wherever the focus is.
pub const PICKS_FILE: Key = Key::F10;

/// What the root says through its host once its host answered `PICKS_FILE`, followed by the
/// file's name and its length in bytes, as NAME:LENGTH, or `none` if the person cancelled, or why
/// it could not.
pub const PICKED: &str = "picked:";

/// The key that opens the root's second window (`SECOND_WINDOW`) beside its host's own, and
/// closes it again (projects/be3/plans/host_as_platform_adapter.md, step 23): intercepted wherever
/// the focus is.
pub const OPENS_WINDOW: Key = Key::F11;

/// The key that makes the root ask its host to open a window by the host's own window's id
/// (be-lib-ui-types' `WindowId::MAIN`), which the host closes again: intercepted wherever the
/// focus is.
pub const OPENS_MAIN_WINDOW: Key = Key::F1;

/// What the root says through its host as its host reports one of its windows closed (or not
/// opened), followed by the window's id.
pub const WINDOW_CLOSED: &str = "window-closed:";

/// The root's offscreen window (be-lib-ui-types' `WindowPlacement::Offscreen`), opened and
/// closed again with Shift and `OPENS_WINDOW`, by the id it opens it with. It is
/// `OFFSCREEN_SIZE` points filled with `OFFSCREEN_COLOR`, the triangle's screen over it at its
/// top left, which the root's own window shows at `OFFSCREEN_ORIGIN` while it is open.
pub const OFFSCREEN_WINDOW: u64 = 9;

/// As large as the triangle's screen (`SCREEN_SIZE`).
pub const OFFSCREEN_SIZE: (f32, f32) = (320.0, 200.0);

/// Where the root's own window shows its offscreen window, in points: below and right of the
/// root's own surface.
pub const OFFSCREEN_ORIGIN: (f32, f32) = (480.0, 300.0);

/// The offscreen window's one layer.
pub const OFFSCREEN_LAYER: LayerId = LayerId(9);

/// The layer of the root's own window showing its offscreen window.
pub const OFFSCREEN_SHOWN: LayerId = LayerId(10);

/// What the offscreen window is filled with, as sRGB red, green, blue and alpha: an orange
/// unlike anything else it draws.
pub const OFFSCREEN_COLOR: [u8; 4] = [220, 130, 30, 255];

/// The root's second window, by the id it opens it with.
pub const SECOND_WINDOW: u64 = 7;

/// The second window's size, in points, which `SECOND_LAYER` fills.
pub const SECOND_SIZE: (f32, f32) = (160.0, 100.0);

/// The cursor the root asks of its second window, unlike any its own window asks.
pub const SECOND_CURSOR: be_lib_ui_types::CursorIcon = be_lib_ui_types::CursorIcon::Crosshair;

/// What the root says through its host as a press lands in its second window, followed by where,
/// in that window's points, as X,Y rounded.
pub const SECOND_PRESSED: &str = "second-pressed:";

/// The one layer of the second window: `SECOND_COLOR` over all of it.
pub const SECOND_LAYER: LayerId = LayerId(8);

/// What the second window is filled with, as sRGB red, green, blue and alpha: a green unlike the
/// root's own surface.
pub const SECOND_COLOR: [u8; 4] = [40, 160, 90, 255];

/// The key that makes the root ask its host where to save `SAVED_FILE`, holding `SAVED_TEXT`,
/// for the triangle's instance (`host.save-file`), and say how it went (`SAVED`): intercepted
/// wherever the focus is.
pub const SAVES_FILE: Key = Key::F12;

/// The name of the file `SAVES_FILE` saves.
pub const SAVED_FILE: &str = "saved-by-the-root.txt";

/// What the file `SAVES_FILE` saves holds.
pub const SAVED_TEXT: &str = "The root saved this";

/// What the root says through its host once its host answered `SAVES_FILE`, followed by
/// `saved`, `cancelled` or why it failed.
pub const SAVED: &str = "saved:";

/// The page the root opens through its host, once it started the stack (`STARTS_STACK`), each
/// time it tells its apps a new catalog
/// (`be_sdk_root::told_catalog`): this, followed by which telling it was.
pub const CATALOG_TOLD: &str = "be-root-testing:catalog-told:";

/// The page the root opens through its host once an instance it reached before is dropped.
pub const STACK_LET_GO: &str = "stack-let-go";

/// The local account the root adds through the stack once it started it, reaching the stack
/// through the instance (`be_sdk_root::stack::reach_through`): the instance keeps it in its
/// own directory (`STACK_FILES`).
pub const STACK_ACCOUNT: &str = "Kept by the stack";

/// The page the root opens through its host, followed by the account's name, once the view the
/// stack's instance shows (`Stack::core`) lists the account it added: what a test reads of it.
pub const CORE_SHOWS: &str = "core-shows:";

/// The page the root opens through its host once a notice of the stack's instance reaches it
/// (`Stack::notices`), and the one once that notice, dismissed, goes.
pub const NOTICE_SHOWN: &str = "notice-shown";
pub const NOTICE_GONE: &str = "notice-gone";

/// The page the root opens through its host once the stack's instance shows a session of the
/// organization it opened (`core-view`'s `showing`), which it made with a device profile for
/// this device and lists among the organization's sessions.
pub const SESSION_SHOWN: &str = "session-shown";

/// The page the root opens through its host, followed by the name, once the stack's instance
/// names the block of the session it shows (`block-names`).
pub const SESSION_NAMED: &str = "session-named:";

/// The page the root opens through its host, followed by why, when the stack's instance refuses
/// the host's writes to its settings, which the root relays (`be_sdk_root::stack::relay_settings`).
pub const SETTINGS_REFUSED: &str = "settings-refused:";

#[cfg(target_arch = "wasm32")]
mod guest;
