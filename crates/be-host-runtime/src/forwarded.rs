//! be-host-runtime's `Forwarded`: be-host-blocks' (`be_host_blocks::forwarded`), reaching
//! be-host-runtime through `Outside`.

/// One app a root guest embeds, as be-host-runtime's host serves it.
pub type Forwarded = be_host_blocks::forwarded::Forwarded<crate::instances::Outside>;

#[cfg(test)]
mod tests;
