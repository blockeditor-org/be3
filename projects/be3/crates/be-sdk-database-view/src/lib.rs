//! A view of a database table: what it shows, in which order, what is done to it, and the grid that
//! draws and edits it. The database app shows its tables with it.

pub mod bar;
pub mod clip;
pub mod grid;
pub mod groups;
pub mod sheets;
pub mod sort;
pub mod styles;
pub mod table;

#[cfg(test)]
mod tests;
