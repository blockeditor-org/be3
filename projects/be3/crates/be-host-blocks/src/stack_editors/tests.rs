use super::*;

mod the_focus_and_presenting_reach_through_what_an_editor_places;

/// The app the tests' editors are of, granted nothing of its own.
fn app() -> AppManifest {
    AppManifest {
        identity: be_sdk_manifest::AppIdentity {
            id: "be3.test".to_owned(),
            name: "Test".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "test.wasm".to_owned(),
        network: Vec::new(),
        extensions: Vec::new(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
    }
}
