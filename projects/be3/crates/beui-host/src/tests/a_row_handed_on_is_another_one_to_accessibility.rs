use super::*;
use std::collections::BTreeMap;

/// A screen reader hears of one item leaving and another coming, never of one that is now called
/// something else: no node is ever told with the label of another row.
#[test]
fn a_row_handed_on_is_another_one_to_accessibility() {
    let _root = crate::reactive::RootScope::new();
    let mut tree = LongTree::new();
    let mut told = BTreeMap::new();
    for step in 0..40 {
        tree.scroll_to(step as f32 * 90.0);
        let document = tree.harness.document();
        let view = document.accessibility_view().expect("it is described");
        let ids = tree.harness.test_ids();
        let rows = ids.iter().filter_map(|(id, _)| {
            id.strip_prefix("row.")?
                .strip_suffix(".row")?
                .parse::<usize>()
                .ok()
        });
        for key in rows {
            for part in ["row", "text", "done"] {
                let node = tree.harness.find(&format!("row.{key}.{part}"));
                let known = *told.entry(view.id_of(node)).or_insert(key);
                assert_eq!(known, key, "a node is one row's");
            }
        }
    }
    assert!(told.len() > 300, "{} nodes were told", told.len());
}
