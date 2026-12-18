//! What the host serves an editor of a block, apart from drawing it
//! (projects/be3/plans/host_as_platform_adapter.md, The block stack): built on by be-host-runtime, which
//! serves its own apps' editors and those a root embeds (`Forwarded`), and by the block stack's
//! instance. It links no beui, wgpu or V8.
//!
//! - `heads`: the stored heads an editor's blocks follow (`Heads`), read off its thread.
//! - `members`: a block's members by name, read off its thread (`Members`).
//! - `published`: the interfaces the host publishes its editors, and which a platform offers.
//! - `cuts`: where a cut block reference was cut from, so a paste can move it.
//! - `forwarded`: the host's end of an app a root guest embeds (`Forwarded`), over `serving`.
//! - `serving`: what the host serves an app's editors of their blocks (`Serving`), reaching the
//!   host that runs it through `ServingHost`.

pub mod apps;
pub mod artifacts;
pub mod child_status;
pub mod creations;
pub mod cuts;
pub mod dialogs;
pub mod forwarded;
pub mod heads;
pub mod hosting;
pub mod instance_host;
pub mod instance_services;
pub mod members;
pub mod placing;
pub mod platform_grant;
pub mod published;
pub mod quick_open;
pub mod read_from;
pub mod reveals;
pub mod serving;
#[cfg(be_guest)]
pub mod stack_editors;
pub mod transfers;
