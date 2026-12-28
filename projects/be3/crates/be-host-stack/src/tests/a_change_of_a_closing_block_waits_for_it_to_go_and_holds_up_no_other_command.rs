use super::*;

use be_block_content::{ChildChange, ObjectId};
use be_type_presentation::PresentationContent;

/// A block told to close while the server has yet to order its edit stays until it has. A change
/// of it asked meanwhile is made once it went and opened again, and what is asked of other blocks
/// goes on.
#[test]
fn a_change_of_a_closing_block_waits_for_it_to_go_and_holds_up_no_other_command() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    wait_until("knew the block's type", |_| {
        is_known(PresentationContent::CONTENT_TYPE)
    });
    let [container, editing] = [(); 2].map(|()| Uuid::new_v4());
    let add_child = || {
        change_child(
            container,
            PresentationContent::CONTENT_TYPE,
            ChildChange::Add(Uuid::new_v4()),
        )
    };
    make(container, PresentationContent::CONTENT_TYPE);
    make(editing, CounterContent::CONTENT_TYPE);
    open(container, PresentationContent::CONTENT_TYPE);
    open(editing, CounterContent::CONTENT_TYPE);
    add(editing, 1);
    wait_for_count(editing, 1);
    assert!(made(add_child()));
    flush_and_send();

    harness.relay().hold_requests(true);
    let slide = PresentationContent::default()
        .root()
        .insert(ObjectId::new(), 0, Uuid::new_v4());
    operate(container, PresentationContent::encode_operation(&slide));
    wait_until("showed the slide", |shared| {
        slides(shared, container) == Some(2)
    });
    close(container);
    let waiting = add_child().expect("the container's type is known");
    add(editing, 2);
    wait_for_count(editing, 3);
    assert_eq!(waiting.answer(), None, "the container has yet to close");

    harness.relay().hold_requests(false);
    assert!(made(Some(waiting)));
    open(container, PresentationContent::CONTENT_TYPE);
    wait_until("opened it with all three", |shared| {
        slides(shared, container) == Some(3)
    });
}

fn slides(shared: &Shared, block: Uuid) -> Option<usize> {
    let held = shared.blocks.get(&block)?;
    let presentation = PresentationContent::decode(held.bytes()).ok()?;
    Some(presentation.root().slides.len())
}
