use beui_core::pixels::Shift;

use crate::behind::copies;

#[test]
fn what_a_scroll_moved_is_copied_but_for_what_is_painted_over_it() {
    let fling = Shift {
        from: [0, 10, 100, 90],
        to: [0, 0, 100, 90],
    };
    assert_eq!(
        copies(fling, &[[0, 90, 100, 10]]).collect::<Vec<_>>(),
        [fling]
    );
    assert_eq!(copies(fling, &[[0, 0, 100, 100]]).count(), 0);
    assert_eq!(copies(fling, &[[0, 40, 100, 20]]).count(), 2);
}
