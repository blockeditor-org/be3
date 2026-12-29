use super::*;

#[test]
fn a_triangle_asks_to_be_painted_until_it_has_been() {
    let mut handler = Triangle::views(&Module::default());
    let frames = handler.frame(&[region()]);
    let [frame] = frames.as_slice() else {
        panic!("one region framed gets one frame");
    };
    assert!(frame.changed);
    assert_eq!(frame.repaint_after, None);
    assert_eq!(frame.painted, vec![region().rect]);
}
