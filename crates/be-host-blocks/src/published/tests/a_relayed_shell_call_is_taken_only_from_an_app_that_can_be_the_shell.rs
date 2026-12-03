use be_sdk_api::ScreenInput;
use be_sdk_api::ops::wire::{Schema, encode};

use super::*;

fn app(id: &str, editor: uuid::Uuid) -> std::sync::Arc<AppManifest> {
    std::sync::Arc::new(AppManifest {
        identity: be_sdk_manifest::AppIdentity {
            id: id.to_owned(),
            name: id.to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: vec![be_sdk_manifest::EditorManifest {
            id: editor.into_bytes(),
            name: id.to_owned(),
            edits: be_sdk_api::Edits::Any,
            display_name: id.to_owned(),
            icon: String::new(),
            templates: Vec::new(),
            interaction: Default::default(),
            capabilities: Default::default(),
            resize: Default::default(),
            views: Vec::new(),
            accepts: Vec::new(),
            opens: Vec::new(),
            exporters: Vec::new(),
        }],
        block_types: Vec::new(),
        entry_point: "app.wasm".to_owned(),
        network: Vec::new(),
        extensions: vec!["be3:desktop".to_owned()],
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    })
}

/// The stack's word that the editor making a relayed call is the session's shell is taken only
/// for an app the host knows can be one, declaring an editor a session opens in
/// (`can_be_shell`): a shell's call from any other is refused, though its manifest grants the
/// extension.
#[test]
fn a_relayed_shell_call_is_taken_only_from_an_app_that_can_be_the_shell() {
    let _offering = offering();
    serve_offer(be_wasm_stack_api::PublishedOffer {
        platform: be_wasm_stack_api::HostPlatform::Linux,
        desktop: false,
    });
    let manifests = [
        app("be3.desktop", be_block::DESKTOP_EDITOR),
        app("be3.settings", uuid::Uuid::from_u128(5)),
    ];
    let app_of = |instance: u64| match instance {
        1 => Some("be3.desktop".to_owned()),
        2 => Some("be3.settings".to_owned()),
        _ => None,
    };
    let walls = |instance: u64| be_wasm_stack_api::PublishedCall {
        instance,
        shell: true,
        method: be_sdk_api::desktop::displays::__args::DISPLAYS_SET_SCREEN_INPUT,
        args: encode::<Schema, _>(
            &be_sdk_api::desktop::displays::__args::DisplaysSetScreenInputArgs {
                input: ScreenInput {
                    walls: Vec::new(),
                    regions: Vec::new(),
                },
            },
        ),
    };
    let admitted = admit_relayed(vec![walls(1), walls(2)], app_of, &manifests);
    assert_eq!(
        admitted.len(),
        1,
        "only the desktop's shell walls the pointer"
    );
    assert!(can_be_shell(&manifests[0]));
    assert!(!can_be_shell(&manifests[1]));
    forget_served_offer();
}
