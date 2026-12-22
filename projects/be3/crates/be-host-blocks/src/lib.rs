//! What the host serves an editor of a block, apart from drawing it
//! (projects/be3/plans/host_as_platform_adapter.md, The block stack): built on by the block stack's
//! instance, which serves the editors of the apps a root embeds (`ServedApp`). It links no beui, wgpu or V8.
//!
//! - `heads`: the stored heads an editor's blocks follow (`Heads`), read off its thread.
//! - `members`: a block's members by name, read off its thread (`Members`).
//! - `cuts`: where a cut block reference was cut from, so a paste can move it.
//! - `served_app`: the host's end of an app a root guest embeds (`ServedApp`), over `serving`.
//! - `serving`: what the host serves an app's editors of their blocks (`Serving`), reaching the
//!   host that runs it through `ServingHost`.

pub mod apps;
pub mod artifacts;
pub mod child_status;
pub mod creations;
pub mod cuts;
pub mod dialogs;
pub mod heads;
pub mod hosting;
pub mod instance_host;
pub mod instance_services;
pub mod members;
pub mod placing;
pub mod quick_open;
pub mod read_from;
pub mod reveals;
pub mod served_app;
pub mod serving;
#[cfg(be_guest)]
pub mod stack_editors;
pub mod transfers;
