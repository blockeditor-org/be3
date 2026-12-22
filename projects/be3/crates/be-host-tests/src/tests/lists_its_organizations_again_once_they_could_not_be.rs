use super::*;

/// Whether `args` of a call of `method` read the account's organizations.
fn lists_organizations(method: be_wasm_ops::MethodId, args: &[u8]) -> bool {
    method == be_block_protocol::server::__args::SERVER_READ
        && be_wasm_ops::wire::decode::<
            be_wasm_ops::wire::Schema,
            be_block_protocol::server::__args::ServerReadArgs,
        >(args)
        .is_some_and(|asked| matches!(asked.query, be_block_protocol::Query::Organizations))
}

#[test]
fn lists_its_organizations_again_once_they_could_not_be() {
    // A device signed in whose first listing of its organizations the network drops, with none
    // listed before to show, says they could not be listed; Retry lists them, and its organization opens.
    let server = server();
    let dev = server.account("Dev");
    server.refuse(Some(std::sync::Arc::new(lists_organizations)));
    let mut host = HostTest::device_until(&dev, "Label value=\"Could not load organizations.\"");
    host.snapshot("be_root_shows_its_organizations_could_not_be_listed");
    server.refuse(None);
    host.click("Button \"Retry\"");
    // Listed, the dev workspace opens its organization.
    host.wait("#file-tree.host-menu");
    host.close();
}
