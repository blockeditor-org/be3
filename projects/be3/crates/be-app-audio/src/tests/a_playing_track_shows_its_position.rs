use super::*;

#[test]
fn a_playing_track_shows_its_position() {
    let (mut test, _) = editor_of(AudioFile::from_file("long.wav", wav(1000, 200_000)));
    // The device plays nothing yet: the track keeps playing as far as the editor knows.
    test.sound().hold(true);

    test.click("audio.play");
    test.advance(std::time::Duration::from_secs(65));
    test.run();

    assert_eq!(
        test.label("audio.position"),
        "1:05 / 3:20",
        "the position counts on the editor's clock while it plays"
    );
    test.snapshot("a_playing_track_shows_its_position");
}
