use super::*;

/// The host enforces the lock on the pictures it gives a root in space, not on what that root
/// shows: one that goes on drawing the first picture it was given, which shows the session, has
/// nothing left to draw once the session locks.
#[test]
fn a_locked_session_leaves_nothing_to_a_root_in_space_that_goes_on_drawing_an_old_picture() {
    let mut host = HostTest::start(Options {
        gpu: true,
        space: Some(be_space_testing::ENTRY),
        ..Options::default()
    });
    let colors = |host: &mut HostTest| {
        let (_, _, rgba) = host.shot();
        let pixels = rgba.chunks_exact(4).map(<[u8]>::to_vec);
        pixels.collect::<std::collections::BTreeSet<_>>().len()
    };
    assert!(colors(&mut host) > 10, "it shows be-root's session");
    host.lock();
    for shot in 0..4 {
        assert_eq!(
            colors(&mut host),
            1,
            "the window shows nothing of the session in shot {shot} of the lock"
        );
    }
    host.run(&["settle"]);
    assert_eq!(colors(&mut host), 1, "nor once be-root shows its lock");
    host.close();
}
