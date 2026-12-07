//! be-block-client running in a guest: the tests
//! that spawn crates/be-block-client-guest-testing, whose peer reaches a server here only
//! through the capabilities granted it, served by `net::Native`.

#[cfg(test)]
mod tests;
