use be_wasm_ops::OpKind;

/// The kind of the op the method of `host` whose name ends with `name` starts.
fn kind(name: &str) -> OpKind {
    crate::host::METHODS
        .iter()
        .find(|method| method.name.ends_with(name))
        .unwrap_or_else(|| panic!("no method is named {name}"))
        .op
}

/// A type module's frame clock is a watch, and its sleeps, which a host counts as timers
/// once due rather than as ops, are standing; what it asks its host to load is awaited.
#[test]
fn a_type_modules_clock_is_a_watch_and_its_sleeps_are_standing() {
    assert_eq!(kind("#clock"), OpKind::Watched);
    assert_eq!(kind("#sleep_until"), OpKind::Standing);
    assert_eq!(kind("#load"), OpKind::Awaited);
}
