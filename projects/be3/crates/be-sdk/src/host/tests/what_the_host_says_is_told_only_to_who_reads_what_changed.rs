use super::*;
use crate::{BlockInfo, BlockParent, BlockQuery, BlockSize, Focus, Search, SearchResults};

#[test]
fn what_the_host_says_is_told_only_to_who_reads_what_changed() {
    let host = Host::new(Waker::new(|| {}));
    let [notes, plans, gone] = [10, 11, 12].map(Uuid::from_u128);
    let query = BlockQuery::References(Uuid::from_u128(1));
    let search = Search {
        text: "notes".to_owned(),
        within: None,
        types: Vec::new(),
        most: 50,
    };
    let told = Rc::<RefCell<Vec<&str>>>::default();
    let hear = |name| {
        let told = Rc::clone(&told);
        move || told.borrow_mut().push(name)
    };
    let owner = crate::testing::open(&host, Uuid::nil());
    let editor = *owner;
    let _heard = [
        editor.blocks(query).on_change(hear("blocks")),
        editor.block_size(query, notes).on_change(hear("notes")),
        editor.block_size(query, plans).on_change(hear("plans")),
        editor.block_size(query, gone).on_change(hear("gone")),
        editor.search(search.clone()).on_change(hear("search")),
        editor.focused().on_change(hear("focus")),
    ];
    let say = |size: u64| {
        host.set_blocks(
            query,
            vec![BlockInfo::new(notes, Uuid::nil(), BlockParent::Root)],
        );
        host.set_sizes(
            query,
            [(notes, size), (plans, 1)].map(|(block_id, tree)| BlockSize {
                block_id,
                own: 1,
                tree,
            }),
        );
        host.set_search(search.clone(), SearchResults::default());
        host.set_focused(Focus::default());
    };

    say(2);
    let mut first = told.take();
    first.sort_unstable();
    assert_eq!(first, ["blocks", "gone", "notes", "plans", "search"]);
    assert_eq!(editor.block_size(query, gone).current(), Ok(None));

    say(2);
    assert_eq!(told.take(), [""; 0], "nothing changed");
    say(3);
    assert_eq!(told.take(), ["notes"], "one size changed");
}
