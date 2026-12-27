use super::*;

/// A frame that ends inside its head is refused, as is one whose head carries nothing yet has
/// something after it.
#[test]
fn a_frame_cut_short_is_refused() {
    let frame = FrameHead::Cancel { op: 1 }.frame(&Carried::default());
    assert!(FrameHead::of(&frame).is_ok());
    for end in 0..frame.len() {
        assert!(FrameHead::of(&frame[..end]).is_err(), "{end} bytes of it");
    }
    let mut host = Connection::new(Side::Host);
    assert!(host.receive(&frame).is_ok());
    assert!(
        host.receive(&FrameHead::Cancel { op: 1 }.frame(&Carried::encoded(b"more".to_vec())))
            .is_err()
    );
}
