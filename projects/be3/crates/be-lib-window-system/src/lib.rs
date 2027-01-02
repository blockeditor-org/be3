//! A window system's contract, as SDL or GLFW offer one, knowing nothing of beui
//! (projects/be3/plans/beui_platforms_stand_alone.md): the clipboard (`clip`, `clipboard`), picking
//! and saving files, opening a link (`links`), what the program is opened with (`opened`), the
//! displays (`display`), top-level windows beside the main one (`top_level`), an e-paper one's
//! handle (`epaper`), what a window shows and what its platform reports of it (`window`), the
//! events a platform hands an app (`event`), the `App` a platform runs and the `PlatformHandle` it
//! calls back on (`app`, `platform`), and the touch cursor.

pub mod accessibility;
pub mod app;
pub mod clip;
pub mod clipboard;
pub mod controller;
pub mod display;
pub mod epaper;
pub mod event;
pub mod file_picker;
pub mod file_saver;
pub mod links;
pub mod opened;
pub mod platform;
pub mod top_level;
pub mod touch_cursor;
pub mod window;
