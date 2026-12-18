use super::*;

/// A frame's head (its kind, op, a start's parent, method and whether it is standing) is read without what it carries,
/// as decoding the whole frame reads it, and a start is given no parent by copying its arguments
/// across as they were encoded: whatever the parent and method, and arguments whose length takes
/// one byte, two or three to encode, as a start the connection frames itself is. A head is read
/// from a frame's first bytes alone too (`of_start`), as the web's capabilities shim hands them.
#[test]
fn a_frames_head_is_read_and_its_parent_dropped_without_decoding_what_it_carries() {
    let start = |parent, method, standing, args: &[u8]| {
        encode_frame(&Frame::Start {
            op: 7,
            parent,
            method,
            standing,
            args: args.to_vec(),
        })
    };
    for parent in [None, Some(0), Some(u64::MAX)] {
        for (method, standing) in [(0, false), (u32::MAX, true)] {
            for args in [vec![], vec![1; 127], vec![2; 128], vec![3; 16384]] {
                let frame = start(parent, method, standing, &args);
                let Ok(Frame::Start {
                    op,
                    parent: decoded_parent,
                    method: decoded_method,
                    standing: decoded_standing,
                    ..
                }) = decode_frame::<Frame>(&frame)
                else {
                    panic!("a start decodes");
                };
                assert_eq!(
                    FrameHead::of(&frame),
                    Ok(FrameHead::Start {
                        op,
                        parent: decoded_parent,
                        method: decoded_method,
                        standing: decoded_standing,
                    }),
                    "{parent:?} {method} {}",
                    args.len()
                );
                assert_eq!(
                    FrameHead::of_start(&frame[..frame.len().min(64)]),
                    FrameHead::of(&frame),
                    "a start's head is read from its first bytes alone: {parent:?} {method} {}",
                    args.len()
                );
                assert_eq!(
                    start_frame(
                        FrameHead::Start {
                            op: 7,
                            parent,
                            method,
                            standing,
                        },
                        &args
                    ),
                    frame,
                    "a start is framed as postcard encodes it: {parent:?} {method} {}",
                    args.len()
                );
                assert_eq!(
                    unparented_start(&frame),
                    Ok(start(None, method, standing, &args)),
                    "{parent:?} {method} {}",
                    args.len()
                );
            }
        }
    }

    let completed = encode_frame(&Frame::Complete {
        op: 9,
        outcome: Outcome::Ok(vec![1, 2, 3].into()),
    });
    assert_eq!(FrameHead::of(&completed).map(FrameHead::op), Ok(9));
    assert!(
        unparented_start(&completed).is_err(),
        "only a start is given no parent"
    );
    let frame = start(Some(5), 3, false, b"args");
    assert!(
        FrameHead::of(&frame[..frame.len() - 1]).is_err(),
        "a frame cut short"
    );
    assert_eq!(
        FrameHead::of_start(&frame[..frame.len() - 1]),
        FrameHead::of(&frame),
        "a frame's start reads as its head, its length unchecked"
    );
    assert!(
        FrameHead::of_start(&frame[..3]).is_err(),
        "no head in three bytes"
    );
}
