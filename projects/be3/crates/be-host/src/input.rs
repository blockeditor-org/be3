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
        .map(|kept| InputConfig::decode(&kept))
        .transpose()
        .unwrap_or_else(|error| {
            eprintln!("be-host: {error}");
            None
        });
    apply(config.unwrap_or_default());
}

/// Reads the input devices as `config`, encoded, says, and keeps it on the device. Answers
/// whether the platform takes any of it.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn configure(store: &HostStateStore, config: &[u8]) -> bool {
    let taken = match InputConfig::decode(config) {
        Ok(config) => apply(config),
        Err(error) => {
            be_host_base::notices::report(error);
            false
        }
    };
    if taken && let Err(error) = store.keep(Kept::Input, config.to_vec()) {
        eprintln!("be-host: the input devices' setup was not kept on this device: {error}");
    }
    taken
}
