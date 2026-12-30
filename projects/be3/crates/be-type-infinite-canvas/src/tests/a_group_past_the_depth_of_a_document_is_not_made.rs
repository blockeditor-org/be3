use super::*;

/// A document nests only so deep. A group that would not fit is not made at all, rather than left
/// without what it was to hold.
#[test]
fn a_group_past_the_depth_of_a_document_is_not_made() {
    let (mut content, ids) = squares(2);
    let mut top = ids[0];
    let mut depth = 1;
    loop {
        let (next, group) = grouped(&content, &[top]);
        if next.root() == content.root() {
            break;
        }
        (content, top) = (next, group);
        depth += 1;
    }
    assert_eq!(depth, 30);
    assert_eq!(Canvas::ids(&content).len(), 31);
    assert_eq!(middle(&content, ids[0]), (0.0, 0.0));
}
