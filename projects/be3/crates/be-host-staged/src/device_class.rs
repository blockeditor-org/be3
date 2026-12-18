//! The kind of device the block stack runs on, as `be3:stack`'s `start` carries it to the stack's
//! instance and as the device profiles it makes take it (be-block's `DeviceClass`).

/// As the stack's instance is told it.
pub fn to_stack(class: be_block::DeviceClass) -> be_wasm_stack_api::DeviceClass {
    match class {
        be_block::DeviceClass::Desktop => be_wasm_stack_api::DeviceClass::Desktop,
        be_block::DeviceClass::Phone => be_wasm_stack_api::DeviceClass::Phone,
        be_block::DeviceClass::Tablet => be_wasm_stack_api::DeviceClass::Tablet,
        be_block::DeviceClass::EpaperTablet => be_wasm_stack_api::DeviceClass::EpaperTablet,
    }
}

/// As the stack's instance hears it.
pub fn from_stack(class: be_wasm_stack_api::DeviceClass) -> be_block::DeviceClass {
    match class {
        be_wasm_stack_api::DeviceClass::Desktop => be_block::DeviceClass::Desktop,
        be_wasm_stack_api::DeviceClass::Phone => be_block::DeviceClass::Phone,
        be_wasm_stack_api::DeviceClass::Tablet => be_block::DeviceClass::Tablet,
        be_wasm_stack_api::DeviceClass::EpaperTablet => be_block::DeviceClass::EpaperTablet,
    }
}

/// The name a host gives the device it runs on, which a device profile and a session it makes
/// for it take: its class's, or "Browser" for be-host's page. Read where be-host itself is
/// built: a guest running the stack (the stack's instance) is handed it (`StartConfig`).
pub fn device_name(class: be_block::DeviceClass) -> &'static str {
    match cfg!(target_arch = "wasm32") {
        true => "Browser",
        false => class.name(),
    }
}
