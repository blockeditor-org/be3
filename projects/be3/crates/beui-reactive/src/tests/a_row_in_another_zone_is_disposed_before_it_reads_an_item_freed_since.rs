use super::*;

#[test]
fn a_row_in_another_zone_is_disposed_before_it_reads_an_item_freed_since() {
    let list = {
        let _zone = enter_zone(7);
        list()
    };
    list.shown.take();
    {
        let _zone = enter_zone(8);
        list.name.set(1);
        list.items.remove(&2);
        flush();
        assert!(list.shown.borrow().is_empty());
    }
    let _zone = enter_zone(7);
    assert_eq!(list.shown.take(), [(10, 1)]);
}
