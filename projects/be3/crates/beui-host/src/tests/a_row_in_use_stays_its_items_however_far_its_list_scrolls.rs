use super::*;

/// Whatever a person has begun in a row goes on in it, out of view too, and the row goes to another
/// item only once that is over.
#[test]
fn a_row_in_use_stays_its_items_however_far_its_list_scrolls() {
    let _root = crate::reactive::RootScope::new();
    for (what, begin, end) in USES {
        let mut tree = LongTree::new();
        begin(&mut tree);
        for far in [FAR, FAR * 1.5, FAR] {
            tree.scroll_to(far);
            assert!(tree.holds(1), "a row with {what} is held");
        }
        assert!(!tree.holds(2), "the rows beside it are not");
        end(&mut tree);
        tree.harness.settle();
        for far in [FAR * 1.5, FAR] {
            tree.scroll_to(far);
        }
        assert!(!tree.holds(1), "a row with {what} over is let go");
    }
}
