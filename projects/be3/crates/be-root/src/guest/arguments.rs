//! What its host was started with that the host does not know itself (`host.arguments`), which is
//! the root's to read.

use be_wasm_root_api::Device;
use be_wasm_root_api::host::guest as host;
use be_wasm_stack_api::DevWorkspace;

const DEV_WORKSPACE: &str = "--dev-workspace";

/// The dev workspace to open, if `--dev-workspace` asks for one: with no server's address a local
/// account's, or on the web one on the page's own server, else one on that server, signing in with
/// the host's secret (`host.secret`) or without one through the browser. An argument the root does
/// not know is an error natively; a page's address may hold what is not for it.
pub(super) async fn read(device: &Device) -> Result<Option<DevWorkspace>, String> {
    let mut server = None;
    for argument in host::arguments().await.unwrap_or_default() {
        server = match argument.split_once('=') {
            None if argument == DEV_WORKSPACE => Some(device.origin.clone()),
            Some((DEV_WORKSPACE, "")) => {
                return Err(format!("{DEV_WORKSPACE}= names no server's address"));
            }
            Some((DEV_WORKSPACE, url)) => Some(Some(url.to_owned())),
            _ if device.origin.is_some() => server,
            _ => return Err(format!("unknown argument {argument}")),
        };
    }
    let Some(server) = server else {
        return Ok(None);
    };
    let secret = host::secret().await.unwrap_or_default();
    let token = secret.and_then(|secret| secret.as_str().map(str::to_owned));
    Ok(Some(DevWorkspace { server, token }))
}
