use accesskit::Role;

use super::*;
use crate::styled::{Dialog, DialogMessage};
use crate::unstyled::DialogKind;

#[test]
fn an_alerts_message_shown_later_above_another_is_read_before_it() {
    let _root = crate::reactive::RootScope::new();
    let synced = create_signal(false);
    let document = build_node(move || {
        view! {
            <Dialog open=true kind=DialogKind::Alert title="Delete drafts?">
                <Show value={synced}>
                    <DialogMessage text="They are gone from every device." />
                </Show>
                <DialogMessage text="They cannot be brought back." />
            </Dialog>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    synced.set(true);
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
