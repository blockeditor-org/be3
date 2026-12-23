//! What its host was started with that the host does not know itself (`host.arguments`), which is
//! the root's to read.

use be_wasm_root_api::Device;
use be_wasm_root_api::host::guest as host;
use be_wasm_stack_api::DevWorkspace;

use crate::dev_workspace_server;

/// The dev workspace to open, if `--dev-workspace` asks for one (`dev_workspace_server`), signing
/// in with the host's secret (`host.secret`) or without one through the browser.
pub(super) async fn read(device: &Device) -> Result<Option<DevWorkspace>, String> {
    let arguments = host::arguments().await.unwrap_or_default();
    let Some(server) = dev_workspace_server(&arguments, device.origin.as_deref())? else {
        return Ok(None);
    };
    let secret = host::secret().await.unwrap_or_default();
    let token = secret.and_then(|secret| secret.as_str().map(str::to_owned));
    Ok(Some(DevWorkspace { server, token }))
}
