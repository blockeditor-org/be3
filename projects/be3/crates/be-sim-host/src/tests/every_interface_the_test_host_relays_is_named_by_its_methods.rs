use std::collections::{BTreeSet, HashMap};

use be_wasm_ops::OpKind;

/// The repository's interfaces, as projects/be3/interfaces.lock numbers them: each `package/interface` and
/// its id, above sixteen bits of which its methods' ids are.
const INTERFACES_LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../interfaces.lock"
));

/// `interfaces` covers every `#[interface]` in the repository but the macro's own tests' and the
/// server's, which crosses the host as a connection's bytes, each method once, so the test host
/// names every op it relays by its method; and what waits for a person is standing, never work.
#[test]
fn every_interface_the_test_host_relays_is_named_by_its_methods() {
    let methods: Vec<&be_wasm_ops::Method> = crate::interfaces().into_iter().flatten().collect();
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
        if key.starts_with("be3:interface-test/") || key.starts_with("be3:server/") {
            continue;
        }
        assert!(
            covered.contains(&id),
            "{key} is not among the interfaces the test host names"
        );
    }
    let kind = |name: &str| {
        methods
            .iter()
            .find(|method| method.name == name)
            .unwrap_or_else(|| panic!("no method is named {name}"))
            .op
    };
    for waits_for_a_person in [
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
