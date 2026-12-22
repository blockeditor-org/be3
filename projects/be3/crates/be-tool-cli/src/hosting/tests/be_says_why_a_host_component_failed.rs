use super::*;

/// The gem hunt's manifest names a host component, but BE_BUNDLE stages its types
/// alone: its app cannot start, and `be BLOCK host` ends, saying so.
#[test]
fn be_says_why_a_host_component_failed() {
    let device = Device::start();
    let hunt = crate::apps::found()
        .manifests()
        .iter()
        .find(|manifest| manifest.identity.id == "be3.gem-hunt")
        .map(|manifest| Uuid::from_bytes(manifest.hosts[0].edits))
        .expect("the gem hunt has a host component");
    let block = device.make(hunt);
    let why = fails(device.task(block, hunt));
    assert!(why.starts_with("Its host component failed: "), "{why}");
}
