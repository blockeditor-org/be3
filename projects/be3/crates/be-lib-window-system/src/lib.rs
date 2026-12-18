//! A window system's contract, as SDL or GLFW offer one, knowing nothing of beui
//! (projects/be3/plans/beui_platforms_stand_alone.md): the clipboard (`clip`, `clipboard`),
//! picking and saving files, what a window shows and what its platform reports of it
//! (`window`), a program's lifecycle and wakers (`app`), and the touch cursor.

pub mod app;
pub mod clip;
pub mod clipboard;
pub mod file_picker;
pub mod file_saver;
pub mod touch_cursor;
pub mod window;
