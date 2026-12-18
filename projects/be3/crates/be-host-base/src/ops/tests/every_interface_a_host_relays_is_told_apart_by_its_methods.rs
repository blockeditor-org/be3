use std::collections::{BTreeSet, HashMap};

use be_wasm_ops::OpKind;

/// The repository's interfaces, as projects/be3/interfaces.lock numbers them: each `package/interface` and
/// its id, above sixteen bits of which its methods' ids are.
const INTERFACES_LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../interfaces.lock"
));

/// `interfaces` covers every `#[interface]` in the repository but the macro's own tests', and
/// every interface of the bindgen worlds a host relays, each method once, so a host tells every op it relays
/// apart by its method; and what waits for a person is standing, never work.
#[test]
fn every_interface_a_host_relays_is_told_apart_by_its_methods() {
    let methods: Vec<&be_wasm_ops::Method> = super::interfaces().into_iter().flatten().collect();
    let mut ids = HashMap::new();
    for method in &methods {
        if let Some(other) = ids.insert(method.id, method.name) {
            panic!("{} and {other} share the id {:#x}", method.name, method.id);
        }
    }
    let covered: BTreeSet<u32> = methods.iter().map(|method| method.id >> 16).collect();
    for line in INTERFACES_LOCK.lines() {
        let mut words = line.split_whitespace();
        let (Some(id), Some(key), None) = (words.next(), words.next(), words.next()) else {
            continue;
        };
        let Ok(id) = id.parse::<u32>() else {
            continue;
        };
        if key.starts_with("be3:interface-test/") {
            continue;
        }
        assert!(
            covered.contains(&id),
            "{key} is not among the interfaces a host relays"
        );
    }
    // The bindgen worlds a host relays over a channel, each naming its interfaces but its local
    // ones (the gpu's are answered on the guest's own thread, and the block protocol's travel
    // over a socket).
    for world in [be_wasm_sandbox_api::embed::INTERFACES] {
        assert!(!world.is_empty(), "a relayed world has an interface");
        for interface in world {
            let named = format!("{interface}#");
            assert!(
                methods
                    .iter()
                    .any(|method| method.name.starts_with(&named)),
                "{interface} is among the interfaces a host relays"
            );
        }
    }
    let kind = |name: &str| {
        methods
            .iter()
            .find(|method| method.name == name)
            .unwrap_or_else(|| panic!("no method is named {name}"))
            .op
    };
    for waits_for_a_person in [
        "be3:app/host_services#pick_file",
        "be3:app/host_services#save_file",
        "be3:app/host_services#export_block",
        "be3:root/host#pick_file",
        "be3:root/host#save_file",
        "be3:stack/services#pick_file",
        "be3:stack/services#save_file",
    ] {
        assert_eq!(
            kind(waits_for_a_person),
            OpKind::Standing,
            "{waits_for_a_person}"
        );
    }
}
