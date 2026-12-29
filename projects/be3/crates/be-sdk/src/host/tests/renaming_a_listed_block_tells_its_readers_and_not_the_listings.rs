use std::cell::Cell;

use super::*;
use crate::{BlockInfo, BlockParent, BlockQuery};

fn named(id: u128, name: &str) -> BlockInfo {
    let mut info = BlockInfo::new(Uuid::from_u128(id), Uuid::from_u128(7), BlockParent::Root);
    info.set_name(name);
    info
}

#[test]
fn renaming_a_listed_block_tells_its_readers_and_not_the_listings() {
    let host = Host::new(Waker::new(|| {}));
    let owner = crate::testing::open(&host, Uuid::nil());
    let editor = *owner;
    let query = BlockQuery::References(Uuid::from_u128(1));
    let ids = editor.block_ids(query);
    host.set_blocks(query, vec![named(10, "Notes"), named(11, "Plans")]);
    assert_eq!(
        ids.current(),
        Ok(vec![Uuid::from_u128(10), Uuid::from_u128(11)])
    );

    let reordered = Rc::new(Cell::new(0));
    let renamed = Rc::new(Cell::new(0));
    let untouched = Rc::new(Cell::new(0));
    let count = |counter: &Rc<Cell<u32>>| {
        let counter = Rc::clone(counter);
        move || counter.set(counter.get() + 1)
    };
    let _order = ids.on_change(count(&reordered));
    let _notes = editor.info(Uuid::from_u128(10)).on_change(count(&renamed));
    let _plans = editor
        .info(Uuid::from_u128(11))
        .on_change(count(&untouched));

    host.set_blocks(query, vec![named(10, "Notes!"), named(11, "Plans")]);
    assert_eq!(
        (reordered.get(), renamed.get(), untouched.get()),
        (0, 1, 0),
        "a rename tells that block's readers, not the listing's order nor the other block's"
    );

    host.set_blocks(query, vec![named(11, "Plans"), named(10, "Notes!")]);
    assert_eq!(
        (reordered.get(), renamed.get(), untouched.get()),
        (1, 1, 0),
        "a reorder tells the listing's order, and no block's info changed"
    );

    host.set_blocks(query, vec![named(11, "Plans")]);
    assert_eq!(reordered.get(), 2, "a block leaving the listing changes it");
    assert_eq!(ids.current(), Ok(vec![Uuid::from_u128(11)]));
}
