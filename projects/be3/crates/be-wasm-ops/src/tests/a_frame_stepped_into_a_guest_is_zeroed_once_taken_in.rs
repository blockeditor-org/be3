use super::*;

/// A guest's executor zeroes each frame it steps in once its connection took it in, as it may
/// carry a secret, and the call refused unserved has its arguments zeroed too; a frame that does
/// not decode is zeroed all the same. The side that starts it leaves the arguments only in the
/// frame it sends.
#[test]
fn a_frame_stepped_into_a_guest_is_zeroed_once_taken_in() {
    let executor = guest::Executor::new(Box::new(|_, _| {
        guest::Serve::Done(Outcome::Err(OpError::Unsupported))
    }));
    let mut host = Connection::new(Side::Host);
    let args = Carried::encoded(SENTINEL.to_vec());
    assert!(
        !frees_the_sentinel_unzeroed(|| {
            host.start(None, method("test#unlock"), args);
        }),
        "the side that starts it zeroes the arguments it framed, leaving them only in the frame"
    );
    let frames = host.take_outbound();
    let mut outbound = Vec::new();
    assert!(
        !frees_the_sentinel_unzeroed(|| executor.step(frames, &mut outbound).unwrap()),
        "the frame and the arguments of the call it started are zeroed"
    );

    let mut garbled = vec![0, 0, 0, 1];
    garbled.extend_from_slice(SENTINEL);
    assert!(
        !frees_the_sentinel_unzeroed(|| {
            assert!(executor.step(vec![garbled], &mut outbound).is_err());
            drop(executor);
        }),
        "a frame that does not decode is zeroed too, and the executor keeps no copy"
    );

    // The watch itself sees a secret freed unzeroed.
    let left = SENTINEL.to_vec();
    assert!(frees_the_sentinel_unzeroed(|| drop(left)));
}
