use std::collections::HashMap;

use be_wasm_ops::OpKind;

/// `interfaces` names every interface of the bindgen worlds a host serves, each method once, so a
/// host names every op it serves by its method; and what waits for a person is standing, never
/// work.
#[test]
fn every_interface_a_host_serves_is_named_by_its_methods() {
    let methods: Vec<&be_wasm_ops::Method> =
        crate::ops::interfaces().into_iter().flatten().collect();
    let mut ids = HashMap::new();
    for method in &methods {
        if let Some(other) = ids.insert(method.id, method.name) {
            panic!("{} and {other} share the id {:#x}", method.name, method.id);
        }
    }
    // The bindgen worlds a host serves over a channel, each naming its interfaces but its local
    // ones (the gpu's are answered on the guest's own thread, and the block protocol's travel
    // over a socket).
    for world in [be_wasm_sandbox_api::embed::INTERFACES] {
        assert!(!world.is_empty(), "a relayed world has an interface");
        for interface in world {
            let named = format!("{interface}#");
            assert!(
                methods.iter().any(|method| method.name.starts_with(&named)),
                "{interface} is among the interfaces a host serves"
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
    ] {
        assert_eq!(
            kind(waits_for_a_person),
            OpKind::Standing,
            "{waits_for_a_person}"
        );
    }
}
