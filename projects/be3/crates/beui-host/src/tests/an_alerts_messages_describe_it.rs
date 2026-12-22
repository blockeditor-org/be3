use accesskit::Role;

use super::*;
use crate::styled::{Dialog, DialogMessage};
use crate::unstyled::DialogKind;

#[test]
fn an_alerts_messages_describe_it() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <Dialog open=true kind=DialogKind::Alert title="Delete drafts?">
                <DialogMessage text="They are gone from every device." />
                <DialogMessage text="They cannot be brought back." />
            </Dialog>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let nodes = harness.accessible();
    let alert = nodes
        .iter()
        .find(|node| node.role() == Role::AlertDialog)
        .expect("the alert is shown");
    assert_eq!(
        alert.description(),
        Some("They are gone from every device. They cannot be brought back.")
    );
}
