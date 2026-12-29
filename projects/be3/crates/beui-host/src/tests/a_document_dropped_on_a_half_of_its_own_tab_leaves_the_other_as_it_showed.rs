use super::*;

/// Of a tab's three documents, the one put beside the others leaves them two.
#[test]
fn a_document_dropped_on_a_half_of_its_own_tab_leaves_the_other_as_it_showed() {
    let mut stack = pages(PHONE_VIEWPORT);
    stack.harness.safe_area = BARS;
    stack.documents();
    let below = pos2(PHONE_VIEWPORT.x / 2.0, PHONE_VIEWPORT.y * 0.75);
    drop_card(&mut stack, 12, below);
    assert!(page(&stack, 11).bottom() <= page(&stack, 12).top());
}
