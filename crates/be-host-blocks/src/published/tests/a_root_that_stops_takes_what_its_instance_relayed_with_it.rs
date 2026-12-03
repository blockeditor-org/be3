use be_sdk_api::MediaRequest;
use be_sdk_api::ops::wire::{Schema, encode};

use super::*;

/// What the block stack's instance relayed is its root's: a root that stops, or another that
/// takes its place, takes the calls not taken yet and the watches with it, and the next is
/// shown what is published afresh (`InstanceRelay`); while no root runs, none is taken in.
#[test]
fn a_root_that_stops_takes_what_its_instance_relayed_with_it() {
    let _offering = offering();
    serve_offer(be_wasm_stack_api::PublishedOffer {
        platform: be_wasm_stack_api::HostPlatform::Linux,
        desktop: false,
    });
    let manifests = [std::sync::Arc::new(AppManifest {
        identity: be_sdk_manifest::AppIdentity {
            id: "be3.settings".to_owned(),
            name: "Settings".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "settings.wasm".to_owned(),
        network: Vec::new(),
        extensions: vec!["be3:desktop".to_owned()],
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    })];
    let app_of = |_: u64| Some("be3.settings".to_owned());
    let mute = || {
        vec![be_wasm_stack_api::PublishedCall {
            instance: 1,
            shell: false,
            method: be_sdk_api::desktop::media::__args::MEDIA_REQUEST,
            args: encode::<Schema, _>(&be_sdk_api::desktop::media::__args::MediaRequestArgs {
                request: MediaRequest::ToggleMute,
            }),
        }]
    };
    let watched = || be_host_base::watches::watched::<be_sdk_api::MediaWatch>();
    let mut relay = InstanceRelay::default();

    relay.calls(mute(), app_of, &manifests);
    assert!(
        be_host_base::watches::take_calls(be_sdk_api::requested::media).is_empty(),
        "none taken in while no root runs"
    );
    assert!(relay.changed_values().is_none());

    relay.root(Some(1));
    assert!(
        relay.changed_values().is_some(),
        "the root is shown what is published"
    );
    assert!(relay.changed_values().is_none(), "once, until it changes");
    relay.calls(mute(), app_of, &manifests);
    be_host_base::watches::relay_watching(
        be_host_base::watches::Relayed::Instance,
        [be_sdk_api::MediaWatch::OPEN],
        [],
    );
    assert!(watched());

    relay.root(Some(2));
    assert!(
        be_host_base::watches::take_calls(be_sdk_api::requested::media).is_empty(),
        "the calls of the root before went with it"
    );
    assert!(!watched(), "and its watches");
    assert!(
        relay.changed_values().is_some(),
        "the next root is shown it afresh"
    );

    relay.calls(mute(), app_of, &manifests);
    relay.root(None);
    assert!(be_host_base::watches::take_calls(be_sdk_api::requested::media).is_empty());
    forget_served_offer();
}
