//! The names of the ops a host relays between itself, the root and the instances they run, which
//! a report of an op names it by (`be_wasm_ops::open::MethodNames`). An op's kind is its `Start`
//! frame's own, so a host relays interfaces it knows no names of.

/// The methods of the interfaces a host serves itself: the app protocol, the root's and the
/// sandbox's, and the capabilities. Each interface's `METHODS`.
pub fn interfaces() -> Vec<&'static [be_wasm_ops::Method]> {
    let mut interfaces = be_sdk_api::editor_app::interfaces();
    interfaces.extend([
        be_wasm_root_api::host::METHODS,
        be_wasm_root_api::input::METHODS,
        be_wasm_root_api::frames::METHODS,
        be_wasm_root_api::status::METHODS,
        be_wasm_root_api::compositor::METHODS,
        be_wasm_root_api::paintings::METHODS,
        be_wasm_root_api::reports::METHODS,
        be_wasm_capabilities_api::audio::METHODS,
        be_wasm_capabilities_api::net::METHODS,
        be_wasm_capabilities_api::timers::METHODS,
        be_wasm_sandbox_api::held::METHODS,
        be_wasm_sandbox_api::sandbox::METHODS,
        be_wasm_sandbox_api::served::METHODS,
    ]);
    interfaces
}

/// Names the ops relayed between the host, the root and the instances they run by their
/// methods, from `interfaces` and `others`, those of interfaces the host does not serve whose
/// names it knows (a test host's, of the block stack's and the type modules'): a host calls it
/// as it starts.
pub fn install_method_names(others: impl IntoIterator<Item = &'static [be_wasm_ops::Method]>) {
    let mut named = interfaces();
    named.extend(others);
    be_wasm_ops::open::MethodNames::of(named).install();
}

#[cfg(test)]
mod tests;
