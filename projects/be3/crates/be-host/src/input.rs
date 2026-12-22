use be_host_base::host_state::{HostStateStore, Kept};
use be_lib_ui_types::InputConfig;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::apply;
#[cfg(target_os = "linux")]
pub(crate) use linux::{run_layout_requests, start};

#[cfg(not(target_os = "linux"))]
pub(crate) fn start(_setup: &be_lib_window_system::app::Setup) {}

/// No other platform lets the host say how it reads its input devices.
#[cfg(not(target_os = "linux"))]
fn apply(_config: InputConfig) -> bool {
    false
}

/// Reads the input devices as this device last kept.
pub(crate) fn boot(store: &HostStateStore) {
    let config = store
        .kept(Kept::Input)
        .map(|kept| be_wasm_schema::decode::<InputConfig>(&kept))
        .transpose()
        .unwrap_or_else(|error| {
            eprintln!("be-host: the input devices' setup kept here could not be read: {error}");
            None
        });
    apply(config.unwrap_or_default());
}

/// Reads the input devices as `config` says, and keeps it on the device. Answers
/// whether the platform takes any of it.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn configure(store: &HostStateStore, config: InputConfig) -> bool {
    let kept = be_wasm_schema::encode(&config).expect("a configuration always encodes");
    let taken = apply(config);
    if taken && let Err(error) = store.keep(Kept::Input, kept) {
        eprintln!("be-host: the input devices' setup was not kept on this device: {error}");
    }
    taken
}
