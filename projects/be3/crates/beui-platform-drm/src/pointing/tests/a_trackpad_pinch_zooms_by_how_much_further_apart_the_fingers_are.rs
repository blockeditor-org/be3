use super::*;

#[test]
fn a_trackpad_pinch_zooms_by_how_much_further_apart_the_fingers_are() {
    assert_eq!(zoomed(1.0, 1.5), Some(1.5));
    assert_eq!(zoomed(1.5, 3.0), Some(2.0));
    assert_eq!(zoomed(3.0, 1.5), Some(0.5));
    assert_eq!(zoomed(1.5, 1.5), None, "they only moved along");
    assert_eq!(zoomed(0.0, 1.0), None);
}
