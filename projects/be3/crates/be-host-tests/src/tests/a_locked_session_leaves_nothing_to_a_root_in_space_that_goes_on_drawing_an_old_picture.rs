use super::*;

/// The host enforces the lock on the pictures it gives a root in space, not on what that root
/// shows: one that goes on drawing every picture it was given has nothing left of the session to
/// draw once it locks. A picture the host withdrew before, as its window was resized, holds
/// nothing already.
#[test]
fn a_locked_session_leaves_nothing_to_a_root_in_space_that_goes_on_drawing_an_old_picture() {
    let mut host = HostTest::start(Options {
        gpu: true,
        space: Some(be_space_testing::ENTRY),
        ..Options::default()
    });
    let [first, last] = colors_of_halves(&mut host);
    assert!(last > 10, "it shows be-root's session: {last} colors");
    assert_eq!(
        first, 1,
        "the picture withdrawn by the resize holds nothing"
    );
    host.lock();
    let locked = host.shot();
    assert_eq!(
        colors_of_halves(&mut host)[0],
        1,
        "the picture from before holds nothing of the session once it locks"
    );
    host.run(&["settle"]);
    host.wait("TextInput \"Password\"");
    assert!(
        host.shot() == locked,
        "the frame that locked it showed be-root's lock already, and nothing else"
    );
    host.close();
}
