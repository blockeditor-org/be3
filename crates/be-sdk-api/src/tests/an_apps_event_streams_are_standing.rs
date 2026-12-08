use super::*;
use be_wasm_ops::{Method, OpKind};

/// The kind of the op the method whose name ends with `name` starts, among `methods`.
fn kind(methods: &[Method], name: &str) -> OpKind {
    methods
        .iter()
        .find(|method| method.name.ends_with(name))
        .unwrap_or_else(|| panic!("no method is named {name}"))
        .op
}

/// What an app keeps asking for as its host has more (its input, what to show, a web view's
/// events, a replica's frames) is standing, so it never holds up settle, while the calls its
/// host answers as work are awaited.
#[test]
fn an_apps_event_streams_are_standing() {
    assert_eq!(
        kind(shell::METHODS, "#web_view.next_events"),
        OpKind::Standing
    );
    assert_eq!(kind(shell::METHODS, "#web_view.load"), OpKind::Awaited);
    assert_eq!(kind(blocks::METHODS, "#replica.frames"), OpKind::Standing);
    assert_eq!(
        kind(blocks::METHODS, "#show_requests.next"),
        OpKind::Standing
    );
    assert_eq!(kind(host::METHODS, "#input.next"), OpKind::Standing);
}
