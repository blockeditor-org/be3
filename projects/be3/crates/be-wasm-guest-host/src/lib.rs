pub mod bell;
pub mod canonical;
mod in_process;
pub mod pipe;
mod presents;
pub mod tally;
#[cfg(not(target_arch = "wasm32"))]
pub mod thread;
#[cfg(target_arch = "wasm32")]
pub mod web;
mod worker;

#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use in_process::InProcess;
pub use presents::Presents;
pub use worker::{
    Channel, Deadline, Event, NOT_RESPONDING, Presented, Produced, Received, STEP_TIMEOUT, STOPPED,
    StepTime, Steps, Worker, wakes,
};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Checks that `path` names a file shipped with the host as a guest may ask for one: a relative
/// path of plain names, each of ASCII letters, digits, `.`, `_` and `-`.
pub fn shipped_path(path: &str) -> Result<(), String> {
    let plain = path.split('/').all(|segment| {
        !matches!(segment, "" | "." | "..")
            && segment
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
    });
    match plain {
        true => Ok(()),
        false => Err(format!("{path:?} is not a plain relative path")),
    }
}
