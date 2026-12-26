use super::*;
use crate::primitives::*;
use crate::reactive::*;
use std::cell::RefCell;

/// A dock's bar shown by its host outlives the dock by a step, even one taken from where it was
/// in that step.
#[test]
fn a_kept_shown_outside_its_keep_alive_empties_when_that_goes() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(true);
    let lent = create_signal(false);
    let taken = create_signal(false);
    let within = store(RefCell::new(None));
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Show value={taken}>
                    <Lent within />
                </Show>
                <Show value={open}>
                    <KeepAlive>
                        <Noted within />
                    </KeepAlive>
                </Show>
                <Show value={lent}>
                    <Lent within />
                </Show>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    lent.set(true);
    harness.frame(Vec::new());
    assert!(harness.document().find_test_id("lent").is_some());
    taken.set(true);
    open.set(false);
    harness.frame(Vec::new());
    assert!(harness.document().find_test_id("lent").is_none());
}

#[component]
fn Noted(within: Stored<RefCell<Option<KeepAliveHandle>>>) -> NodeId {
    *within.value().borrow_mut() = keep_alive();
    view! {
        <Frame width=10.0 height=10.0 />
    }
}

#[component]
fn Lent(within: Stored<RefCell<Option<KeepAliveHandle>>>) -> NodeId {
    let within = within.value().borrow().clone();
    view! {
        <Kept within={within}>
            <Frame @test_id="lent" width=10.0 height=10.0 />
        </Kept>
    }
}
