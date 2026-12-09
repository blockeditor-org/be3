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
