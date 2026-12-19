//! The name the host gives the kind of device it runs on, which the stack's instance is handed
//! (`host.stack-start`) for the device profile and session it makes for it.

/// The name a host gives the device it runs on, which a device profile and a session it makes
/// for it take: its class's, or "Browser" for be-host's page.
pub fn device_name(class: be_wasm_root_api::DeviceClass) -> &'static str {
    if cfg!(target_arch = "wasm32") {
        return "Browser";
    }
    match class {
        be_wasm_root_api::DeviceClass::Desktop => "Desktop",
        be_wasm_root_api::DeviceClass::Phone => "Phone",
        be_wasm_root_api::DeviceClass::Tablet => "Tablet",
        be_wasm_root_api::DeviceClass::EpaperTablet => "E-paper tablet",
    }
}
