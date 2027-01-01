//! Records what a development host's guests are given, and plays each again alone
//! (projects/be3/guides/apps/runtime.md, Recording a guest): `recorder` is what be-wasm-host hands
//! a guest's frames and its host's answers to, `log` is how a guest's recording is written, `logs`
//! the files that hold it, `Archive` the one file of reports a person sends, and `Replay` steps a
//! guest through one with no clock and none of the guests it talked to, and with no gpu but where
//! what it draws is asked for (`Drawn`). `Reports` keeps all of that and what a person or a fault
//! marked (the same guide, Reports).
#![cfg(not(target_arch = "wasm32"))]

mod archive;
mod frames;
mod hash;
mod large;
mod log;
mod logs;
mod recorder;
mod replay;
mod reports;

#[cfg(test)]
mod tests;

pub use archive::{Archive, Marked};
pub use be_host_root::keeper::Placed;
pub use frames::{Frame, frames};
pub use log::Header;
pub use logs::{Unpacked, unpack};
pub use recorder::{Limits, Recorded};
pub use replay::{Drawn, End, Replay, Step};
pub use reports::{About, InPicture, Ran, Reports};
