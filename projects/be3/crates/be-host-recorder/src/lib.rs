//! Records what a development host's guests are given, and plays each again alone
//! (projects/be3/guides/apps/runtime.md, Recording a guest): `Recorder` is what be-wasm-host hands
//! a guest's frames and its host's answers to, `log` is how a guest's recording is written, and
//! `Replay` steps a guest through one with no gpu, no clock and none of the guests it talked to.
//! `Reports` keeps what a person or a fault marked (the same guide, Reports).
#![cfg(not(target_arch = "wasm32"))]

mod hash;
mod large;
mod log;
mod recorder;
mod replay;
mod reports;

#[cfg(test)]
mod tests;

pub use log::Header;
pub use recorder::Recorder;
pub use replay::{End, Replay, Step};
pub use reports::Reports;
