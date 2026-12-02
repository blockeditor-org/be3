use super::*;

/// A frame's head (its kind, op, a start's parent and method) is read without what it carries,
/// and a start is given no parent by copying its arguments across as they were encoded.
#[test]
fn a_frames_head_is_read_and_its_parent_dropped_without_decoding_what_it_carries() {
    let start = |parent| {
        encode_frame(&Frame::Start {
            op: 7,
            parent,
            method: 3 << 16 | 2,
            args: b"hunter2".to_vec(),
        })
    };
    let parented = start(Some(5));
    assert_eq!(
        FrameHead::of(&parented),
        Ok(FrameHead::Start {
            op: 7,
            parent: Some(5),
            method: 3 << 16 | 2,
        })
    );
    assert_eq!(unparented_start(&parented), Ok(start(None)));

    let completed = encode_frame(&Frame::Complete {
        op: 9,
        outcome: Outcome::Ok(vec![1, 2, 3]),
    });
    assert_eq!(FrameHead::of(&completed).map(FrameHead::op), Ok(9));
    assert!(unparented_start(&completed).is_err(), "only a start is given no parent");
    assert!(FrameHead::of(&parented[..parented.len() - 1]).is_err(), "a frame cut short");
}
