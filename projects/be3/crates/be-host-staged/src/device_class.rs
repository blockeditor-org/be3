//! The kind of device the host runs on, as it tells its root (`host.stack-start`), and the name it
//! gives it.

/// As the host tells its root (`host.stack-start`), which tells the stack's instance.
pub fn to_root(class: be_block::DeviceClass) -> be_wasm_root_api::DeviceClass {
    match class {
        be_block::DeviceClass::Desktop => be_wasm_root_api::DeviceClass::Desktop,
        be_block::DeviceClass::Phone => be_wasm_root_api::DeviceClass::Phone,
        be_block::DeviceClass::Tablet => be_wasm_root_api::DeviceClass::Tablet,
        be_block::DeviceClass::EpaperTablet => be_wasm_root_api::DeviceClass::EpaperTablet,
    }
}

/// The name a host gives the device it runs on, which a device profile and a session it makes
/// for it take: its class's, or "Browser" for be-host's page. Read where be-host itself is
/// built: a guest running the stack (the stack's instance) is handed it (`host.stack-start`).
pub fn device_name(class: be_block::DeviceClass) -> &'static str {
    match cfg!(target_arch = "wasm32") {
        true => "Browser",
        false => class.name(),
    }
}
