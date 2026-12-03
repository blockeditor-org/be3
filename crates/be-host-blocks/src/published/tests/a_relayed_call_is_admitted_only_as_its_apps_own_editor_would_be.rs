use be_sdk_api::{MediaRequest, ScreenInput};

use super::*;

fn app(extensions: &[&str]) -> AppManifest {
    AppManifest {
        identity: be_sdk_manifest::AppIdentity {
            id: "be3.settings".to_owned(),
            name: "Settings".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "settings.wasm".to_owned(),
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
    }
}

fn call(method: MethodId, args: Vec<u8>) -> Started {
    Started::new(0, None, method, args)
}

use be_sdk_api::ops::wire::{Schema, encode};

/// A published call relayed from the block stack's instance reaches the platform only where a
/// local editor of its app could make it (`admits`): the app's manifest grants the interface's
/// extension, the host offers the interface, and only the shell makes the shell's calls.
#[test]
fn a_relayed_call_is_admitted_only_as_its_apps_own_editor_would_be() {
    let _offering = offering();
    serve_offer(be_wasm_stack_api::PublishedOffer {
        platform: be_wasm_stack_api::HostPlatform::Linux,
        desktop: false,
    });
    let media = call(
        be_sdk_api::desktop::media::__args::MEDIA_REQUEST,
        encode::<Schema, _>(&be_sdk_api::desktop::media::__args::MediaRequestArgs {
            request: MediaRequest::ToggleMute,
        }),
    );
    let granted = app(&["be3:desktop"]);
    assert!(admits(&granted, false, &media));
    assert!(
        !admits(&app(&[]), false, &media),
        "its manifest does not grant be3:desktop"
    );

    let walls = call(
        be_sdk_api::desktop::displays::__args::DISPLAYS_SET_SCREEN_INPUT,
        encode::<Schema, _>(
            &be_sdk_api::desktop::displays::__args::DisplaysSetScreenInputArgs {
                input: ScreenInput {
                    walls: Vec::new(),
                    regions: Vec::new(),
                },
            },
        ),
    );
    assert!(admits(&granted, true, &walls));
    assert!(
        !admits(&granted, false, &walls),
        "only the shell walls the pointer"
    );

    serve_offer(be_wasm_stack_api::PublishedOffer {
        platform: be_wasm_stack_api::HostPlatform::Windows,
        desktop: true,
    });
    assert!(
        !admits(&granted, false, &media),
        "a host that offers no media"
    );
    forget_served_offer();
}
