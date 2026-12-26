use super::*;

#[test]
fn a_track_played_to_its_end_shows_it_ended() {
    let (mut test, _) = editor();

    test.click("audio.play");
    test.run();

    assert_eq!(
        test.sound().streams()[0].played,
        1000,
        "the device played all of it"
    );
    assert_eq!(
        test.label("audio.position"),
        "0:01 / 0:01",
        "once it ended, it shows its whole length"
    );
}
