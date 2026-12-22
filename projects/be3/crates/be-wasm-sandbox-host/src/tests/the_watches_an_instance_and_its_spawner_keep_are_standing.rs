use be_wasm_ops::{Method, OpKind};

/// The kind of the op the method named `name` starts, among `methods`.
fn kind(methods: &[Method], name: &str) -> OpKind {
    methods
        .iter()
        .find(|method| method.name.ends_with(name))
        .unwrap_or_else(|| panic!("no method is named {name}"))
        .op
}

/// What a spawner keeps open on its instance and an instance on its socket for as long as they
/// live (an instance and a socket, the instance's next frames, the socket's next message) is
/// standing, so it never holds up settle, as is a sleep, while the calls they answer as work are
/// awaited.
#[test]
fn the_watches_an_instance_and_its_spawner_keep_are_standing() {
    let sandbox = be_wasm_sandbox_api::sandbox::METHODS;
    assert_eq!(kind(sandbox, "#[constructor]instance"), OpKind::Standing);
    assert_eq!(kind(sandbox, "#[method]instance.next"), OpKind::Standing);
    for awaited in [
        "#compile",
        "#[method]instance.send",
        "#[method]instance.started",
    ] {
        assert_eq!(kind(sandbox, awaited), OpKind::Awaited, "{awaited}");
    }
    let net = be_wasm_capabilities_api::net::METHODS;
    assert_eq!(kind(net, "#socket.new"), OpKind::Standing);
    assert_eq!(kind(net, "#socket.next"), OpKind::Standing);
    for awaited in ["#fetch", "#socket.opened", "#socket.send"] {
        assert_eq!(kind(net, awaited), OpKind::Awaited, "{awaited}");
    }
    // A sleep counts as a timer once it is due, not as an op.
    let timers = be_wasm_capabilities_api::timers::METHODS;
    assert_eq!(kind(timers, "#sleep_until"), OpKind::Standing);
}
