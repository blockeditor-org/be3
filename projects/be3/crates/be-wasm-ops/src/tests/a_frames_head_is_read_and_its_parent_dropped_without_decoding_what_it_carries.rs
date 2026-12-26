use super::*;

/// A frame's head is read without what it carries, from its first bytes alone too, as the web's
/// capabilities shim hands them (`claims`, which needs at most 64 bytes); what it carries is
/// handed back as it was encoded; and a start is given no parent by copying its arguments
/// across, whatever the parent and method.
#[test]
fn a_frames_head_is_read_and_its_parent_dropped_without_decoding_what_it_carries() {
    let args = vec![3; 16384];
    for parent in [None, Some(0), Some(u64::MAX)] {
        for (method, kind) in [
            (0, OpKind::Awaited),
            (1, OpKind::Told),
            (u32::MAX, OpKind::Standing),
        ] {
            let start = |parent| FrameHead::Start {
                op: u64::MAX,
                parent,
                method,
                kind,
            };
            let frame = start(parent).frame(&Carried::encoded(args.to_vec()));
            assert_eq!(
                FrameHead::split(&frame),
                Ok((start(parent), &args[..])),
                "{parent:?} {method}"
            );
            assert_eq!(
                FrameHead::of(&frame[..64]),
                Ok(start(parent)),
                "a start's head is read from its first bytes alone: {parent:?} {method}"
            );
            assert_eq!(
                unparented_start(&frame),
                Ok(start(None).frame(&Carried::encoded(args.to_vec()))),
                "{parent:?} {method}"
            );
        }
    }

    let completed =
        FrameHead::Complete { op: 9, error: None }.frame(&Carried::encoded(vec![1, 2, 3]));
    assert_eq!(FrameHead::of(&completed).map(FrameHead::op), Ok(9));
    assert!(
        unparented_start(&completed).is_err(),
        "only a start is given no parent"
    );
}
