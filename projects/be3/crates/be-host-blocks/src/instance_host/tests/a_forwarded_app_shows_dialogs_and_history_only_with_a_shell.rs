use super::*;

/// An app the stack serves shows a dialog or a block's history only once one of its editors is
/// the session's shell (`Forwarded::set_shell`), which alone shows them.
#[test]
fn a_forwarded_app_shows_dialogs_and_history_only_with_a_shell() {
    let app = be_sdk_manifest::AppManifest {
        identity: be_sdk_descriptors::AppIdentity {
            id: "be3.shell".to_owned(),
            name: "Shell".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "shell.wasm".to_owned(),
        network: Vec::new(),
        extensions: Vec::new(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    };
    let raised = Raised::default();
    let mut forwarded = crate::forwarded::Forwarded::with_host(
        &app,
        InstanceHost::new(
            0,
            Rc::clone(&raised),
            Hosting::default(),
            Default::default(),
            Default::default(),
        ),
    );
    let block = Uuid::from_u128(1);

    assert!(!forwarded.show_dialog(block, be_sdk_api::ShellDialog::Share));
    assert!(!forwarded.show_history(block, None));
    forwarded.set_shell(EditorInstanceId(1));
    assert!(forwarded.show_dialog(block, be_sdk_api::ShellDialog::Share));
    assert!(forwarded.show_history(block, None));
}
