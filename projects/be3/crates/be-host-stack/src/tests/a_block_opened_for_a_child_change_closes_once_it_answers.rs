use super::*;

use be_block_content::ChildChange;
use be_type_presentation::PresentationContent;

/// A container nobody has open takes a child and closes again, and one a person opened meanwhile
/// or has open stays open. It closes only once what it was given is sealed, and until then stays
/// open: a folder would show without its new block.
#[test]
fn a_block_opened_for_a_child_change_closes_once_it_answers() {
    let harness = Harness::start().on_manual_clock();
    harness.connect();
    wait_until("knew the block's type", |_| {
        is_known(PresentationContent::CONTENT_TYPE)
    });
    let [closed, shown] = [(); 2].map(|()| Uuid::new_v4());
    let changed = |block| {
        change_child(
            block,
            PresentationContent::CONTENT_TYPE,
            ChildChange::Add(Uuid::new_v4()),
        )
    };
    let is_open = |shared: &Shared, block| {
        let open = shared.graph.wanted(Owner::Open);
        open.contains(&Query::Parents(block))
    };
    for block in [closed, shown] {
        make(block, PresentationContent::CONTENT_TYPE);
    }
    let first = changed(shown);
    open(shown, PresentationContent::CONTENT_TYPE);
    assert!(made(first));
    assert!(made(changed(shown)));
    let changes = [changed(closed), changed(closed)];
    assert!(changes.into_iter().all(made));
    let counter = Uuid::new_v4();
    make(counter, CounterContent::CONTENT_TYPE);
    open(counter, CounterContent::CONTENT_TYPE);
    for count in 1..=2 {
        add(counter, 1);
        wait_for_count(counter, count);
    }
    assert!(
        with_shared(|shared| is_open(shared, closed)).expect("the stack runs"),
        "it closed with what it was given not sealed"
    );
    flush();
    wait_until("closed the one nobody opened", |shared| {
        !is_open(shared, closed) && !shared.blocks.contains_key(&closed)
    });
    assert!(
        with_shared(|shared| { is_open(shared, shown) && shared.blocks.contains_key(&shown) })
            .expect("the stack runs")
    );

    // What it was given is there as it opens again.
    open(closed, PresentationContent::CONTENT_TYPE);
    wait_until("opened it with both", |shared| {
        let held = shared.blocks.get(&closed);
        let slides = held.and_then(|held| PresentationContent::decode(held.bytes()).ok());
        slides.is_some_and(|slides| slides.root().slides.len() == 2)
    });
}
