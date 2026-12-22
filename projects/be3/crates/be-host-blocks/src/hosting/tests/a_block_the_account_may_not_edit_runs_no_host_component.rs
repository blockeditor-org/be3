use super::*;

/// What the hosts asked of a fake runner.
#[derive(Default)]
struct Runner {
    editing: Vec<EditorBlock>,
    asked: Vec<String>,
}

impl HostRunner for Runner {
    fn editing_and_hosting(&self) -> (Vec<EditorBlock>, Vec<EditorInstanceId>) {
        (self.editing.clone(), Vec::new())
    }

    fn next_instance(&mut self) -> EditorInstanceId {
        self.asked.push("next instance".to_owned());
        EditorInstanceId(1)
    }

    fn open(
        &mut self,
        _: &Arc<AppManifest>,
        _: Uuid,
        block: EditorBlock,
        _: EditorInstanceId,
    ) -> Opening {
        self.asked.push(format!("open {}", block.id));
        Opening::Starting
    }

    fn failure(&self, _: EditorInstanceId) -> String {
        "it failed".to_owned()
    }

    fn close(&mut self, _: &Arc<AppManifest>, _: EditorInstanceId) {
        self.asked.push("close".to_owned());
    }

    fn set_hosting(&mut self, block: Uuid, _: HostingHere) {
        self.asked.push(format!("hosting {block}"));
    }
}

/// An editor open on a block whose type has a host component starts none while the account
/// may not edit the block (no stack lists it here), and a block not hosted cannot be kept.
#[test]
fn a_block_the_account_may_not_edit_runs_no_host_component() {
    let block_type = Uuid::from_u128(2);
    let app = Arc::new(be_sdk_manifest::AppManifest {
        identity: be_sdk_descriptors::AppIdentity {
            id: "be3.counter".to_owned(),
            name: "Counter".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "counter.wasm".to_owned(),
        network: Vec::new(),
        extensions: Vec::new(),
        block_agents: false,
        sharing: false,
        hosts: vec![be_sdk_manifest::HostManifest {
            id: [3; 16],
            name: "Counter host".to_owned(),
            edits: block_type.into_bytes(),
            levels: Vec::new(),
        }],
        workers: Vec::new(),
        root: false,
        stack: false,
    });
    let types = HostedTypes::of(&[app]);
    let block = Uuid::from_u128(1);
    let mut runner = Runner {
        editing: vec![EditorBlock {
            id: block,
            block_type,
            view_block: None,
        }],
        ..Runner::default()
    };
    let mut hosts = Hosts::default();
    hosts.step(&types, &mut runner, true);
    hosts.keep(block, true);
    hosts.step(&types, &mut runner, true);

    assert!(runner.asked.is_empty(), "asked {:?}", runner.asked);
    assert!(hosts.kept().is_empty());
}
