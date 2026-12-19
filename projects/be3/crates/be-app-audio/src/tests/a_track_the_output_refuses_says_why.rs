use super::*;

#[test]
fn a_track_the_output_refuses_says_why() {
    let (mut test, _) = editor();
    test.sound().refuse("This host has no sound output");

    test.click("audio.play");
    test.run();

    assert_eq!(test.label("audio.error"), "This host has no sound output");
    assert!(
        test.sound().streams()[0].samples.is_empty(),
        "nothing is written to a stream that did not open"
    );
}
