use super::*;

use be_type_example_counter::{Counter, CounterContent};

/// An app gives first content to the block it shows, and to no block it does not hold.
#[test]
fn an_app_seeds_only_blocks_it_holds() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(CounterContent::CONTENT_TYPE);
    let (own, stranger) = (Uuid::new_v4(), made(CounterContent::CONTENT_TYPE));
    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    let mut seed = |block: Uuid| {
        let mut seeded = CounterContent::default();
        seeded.apply(&Counter::add(5));
        editor
            .ask(|| {
                blocks::write_content(
                    block.into_bytes(),
                    CounterContent::CONTENT_TYPE.into_bytes(),
                    seeded.written(),
                    false,
                )
            })
            .take()
    };
    assert_eq!(seed(stranger), Some(Err(OpError::Denied)));
    assert_eq!(seed(own), Some(Ok(())));
    be_host_stack::flush_and_send();
    for (block, expected) in [(own, 5), (stranger, 0)] {
        be_host_stack::open(block, CounterContent::CONTENT_TYPE);
        counted(block, expected);
    }
}
