use std::collections::HashSet;

/// The calls a sandbox instance makes of its host on its one channel (`be3:capabilities`'s net
/// and timers, and the sandbox it may be granted) each have an id of their own, so the host
/// routes each to what answers it.
#[test]
fn the_calls_an_instance_makes_of_its_host_are_numbered_apart() {
    let methods = be_wasm_capabilities_api::net::METHODS
        .iter()
        .chain(be_wasm_capabilities_api::timers::METHODS)
        .chain(be_wasm_sandbox_api::held::METHODS)
        .chain(be_wasm_sandbox_api::sandbox::METHODS)
        .chain(be_wasm_sandbox_api::served::METHODS);
    let mut seen = HashSet::new();
    for method in methods {
        assert!(
            seen.insert(method.id),
            "{} shares its id {:#x} with another call",
            method.name,
            method.id
        );
    }
}
