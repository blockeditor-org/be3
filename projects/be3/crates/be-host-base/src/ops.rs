//! The ops a host relays between itself, the root and the instances they run, told apart as
//! awaited or standing (`be_wasm_ops::open`).

/// The methods of every interface a host relays between itself, the root and the instances
/// they run: the app protocol, the block-type and stack protocols, the root's and the sandbox's,
/// and the capabilities. Each interface's `METHODS`.
pub fn interfaces() -> Vec<&'static [be_wasm_ops::Method]> {
    let mut interfaces = be_sdk_api::editor_app::interfaces();
    interfaces.extend([
        be_sdk_type_api::host::METHODS,
        be_sdk_type_api::replicas::METHODS,
        be_wasm_stack_api::stack::METHODS,
        be_wasm_stack_api::services::METHODS,
        be_wasm_root_api::host::METHODS,
        be_wasm_root_api::input::METHODS,
        be_wasm_root_api::frames::METHODS,
        be_wasm_root_api::stack_state::METHODS,
        be_wasm_root_api::paintings::METHODS,
        be_wasm_capabilities_api::audio::METHODS,
        be_wasm_capabilities_api::net::METHODS,
        be_wasm_capabilities_api::timers::METHODS,
        be_wasm_sandbox_api::embed::METHODS,
    ]);
    interfaces
}

/// Tells every op relayed between the host, the root and the instances apart by its method, as
/// awaited or standing (`be_wasm_ops::open`), from `interfaces`: a host calls it as it starts.
pub fn install_op_kinds() {
    be_wasm_ops::open::Kinds::of(interfaces()).install();
}

#[cfg(test)]
mod tests;
