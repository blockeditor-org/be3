//! The strip and the list of reports (projects/be3/guides/apps/runtime.md, Reports): a root guest a
//! recording be-host runs beside the one it is for, so that it answers when that does not. A tap on
//! the strip marks a moment; the list is where a person writes what went wrong, saves the reports
//! as one file and deletes them. What it shows and asks goes through `be3:root/reports`
//! (be-wasm-root-api). It fills whatever window it is given: the strip alone, or the host's whole
//! window while the list is open.

#[cfg(target_arch = "wasm32")]
mod guest;
