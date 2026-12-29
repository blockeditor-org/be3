use be_sdk::surface::Surface;
use be_sdk::testing::{Host, open};
use std::cell::Cell;

use super::*;

#[test]
fn a_read_in_a_memo_runs_it_again_only_as_the_value_changes() {
    crate::editor::install();
    let host = Host::default();
    let owner = open(&host, Uuid::nil());
    let editor = *owner;
    let _root = RootScope::new();
    let (named, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let listed = |name: &str| {
        let mut info = BlockInfo::new(named, Uuid::from_u128(7), BlockParent::Root);
        info.set_name(name);
        let beside = BlockInfo::new(other, Uuid::from_u128(7), BlockParent::Root);
        host.set_blocks(BlockQuery::Roots, vec![info, beside]);
        Surface::of(editor).begin_frame();
    };
    let _followed = editor.blocks(BlockQuery::Roots);
    let runs = Rc::new(Cell::new((0, 0)));
    let counted = Rc::clone(&runs);
    let name = create_memo(move || {
        let (of_named, of_other) = counted.get();
        counted.set((of_named + 1, of_other));
        editor.info(named).get().and_then(|info| info.name())
    });
    let counted = Rc::clone(&runs);
    let known = create_memo(move || {
        let (of_named, of_other) = counted.get();
        counted.set((of_named, of_other + 1));
        editor.info(other).get().is_some()
    });
    assert_eq!((name.get_untracked(), known.get_untracked()), (None, false));

    listed("Notes");
    assert_eq!(name.get_untracked().as_deref(), Some("Notes"));
    assert!(known.get_untracked());
    let before = runs.get();

    listed("Plans");
    assert_eq!(name.get_untracked().as_deref(), Some("Plans"));
    assert!(known.get_untracked());
    assert_eq!(
        runs.get(),
        (before.0 + 1, before.1),
        "a rename runs what reads that block, and nothing else"
    );
}
