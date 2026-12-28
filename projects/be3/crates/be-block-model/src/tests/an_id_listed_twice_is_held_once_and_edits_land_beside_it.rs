use super::*;
use crate::Items;

#[test]
fn an_id_listed_twice_is_held_once_and_edits_land_beside_it() {
    let [a, b, c, new] = std::array::from_fn(|_| ObjectId::new());
    let mut items = Items::from_ids([a, b, a, c]);
    assert_eq!(items.ids(), [a, b, c]);
    let after = items.resolve(Anchor::After(a));
    assert!(items.insert(new, 7, after));
    assert_eq!(items.ids(), [a, new, b, c]);
    assert_eq!(items.index_of(c), Some(3));
}
