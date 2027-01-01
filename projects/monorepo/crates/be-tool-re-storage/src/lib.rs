//! The build server's storage service (projects/monorepo/guides/build_server.md): the remote execution API's CAS, action cache,
//! ByteStream and Capabilities, with Execute and WaitExecution passed on to Buildbarn's scheduler, on one machine's
//! disk.
//!
//! What it keeps is decided by [`index::Index`]: every action result names the Command that made it, and results whose
//! Commands differ only in the hashes of their `buck-out` paths are versions of one output ([`slot`]). When the disk
//! fills, it drops the outputs of versions older than the newest few first, then blobs no result names, then the
//! newest versions, each least recently used first; and it keeps every blob it told a client it holds for a window,
//! which is how long buck2 goes on believing it ([`store::Config::window`]). A result is kept while its outputs are.

pub mod index;
pub mod key;
pub mod metrics;
pub mod proto;
pub mod server;
pub mod slot;
pub mod store;
pub mod tunnel;

mod db;

#[cfg(test)]
mod tests;
