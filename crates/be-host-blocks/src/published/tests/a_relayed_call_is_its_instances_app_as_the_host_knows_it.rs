use be_sdk_api::MediaRequest;
use be_sdk_api::ops::wire::{Schema, encode};

use super::*;

fn app(id: &str, extensions: &[&str]) -> std::sync::Arc<AppManifest> {
    std::sync::Arc::new(AppManifest {
        identity: be_sdk_manifest::AppIdentity {
            id: id.to_owned(),
            name: id.to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "app.wasm".to_owned(),
        network: Vec::new(),
        extensions: extensions
            .iter()
            .map(|&extension| extension.to_owned())
            .collect(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    })
}

/// A call relayed from the block stack's instance is its editor's app's as the host knows it,
/// from the root's instance the call names, which the host spawned (`admit_relayed`): one naming
/// an instance the host runs no app in is refused, and one from an instance running an app
/// without the interface's extension is refused, whatever the stack or the root say.
#[test]
fn a_relayed_call_is_its_instances_app_as_the_host_knows_it() {
    let _offering = offering();
    serve_offer(be_wasm_stack_api::PublishedOffer {
        platform: be_wasm_stack_api::HostPlatform::Linux,
        desktop: false,
    });
    let manifests = [
        app("be3.settings", &["be3:desktop"]),
        app("be3.text", &[]),
    ];
    let app_of = |instance: u64| match instance {
        1 => Some("be3.settings".to_owned()),
        2 => Some("be3.text".to_owned()),
        _ => None,
    };
    let mute = |instance: u64| be_wasm_stack_api::PublishedCall {
        instance,
        shell: false,
        method: be_sdk_api::desktop::media::__args::MEDIA_REQUEST,
        args: encode::<Schema, _>(&be_sdk_api::desktop::media::__args::MediaRequestArgs {
            request: MediaRequest::ToggleMute,
        }),
    };
    let admitted = admit_relayed(vec![mute(1), mute(2), mute(3)], app_of, &manifests);
    assert_eq!(
        admitted
            .iter()
            .filter_map(be_sdk_api::requested::media)
            .collect::<Vec<_>>(),
        [MediaRequest::ToggleMute],
        "only the call from the instance running the app granted be3:desktop"
    );
    forget_served_offer();
}
