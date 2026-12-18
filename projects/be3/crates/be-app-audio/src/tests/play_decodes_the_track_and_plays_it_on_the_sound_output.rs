use super::*;

/// Play decodes the track in the app and writes it to the sound output the root grants it;
/// play again pauses it, and new content stops it, so the next play plays the new track.
#[test]
fn play_decodes_the_track_and_plays_it_on_the_sound_output() {
    let (mut test, _) = editor();
    test.sound().hold(true);
    assert!(
        test.sound().streams().is_empty(),
        "nothing plays before play"
    );

    test.click("audio.play");
    let streams = test.sound().streams();
    assert_eq!(streams.len(), 1);
    assert_eq!(
        (streams[0].format.rate, streams[0].format.channels),
        (1000, 1)
    );
    assert_eq!(
        streams[0].samples,
        decoded(1000),
        "the whole track is written"
    );
    assert!(!streams[0].paused);

    test.click("audio.play");
    assert!(test.sound().streams()[0].paused, "play again pauses it");

    test.hold(None, AudioFile::from_file("other.wav", wav(1000, 500)));
    test.run();
    assert!(
        !test.sound().streams()[0].open,
        "new content stops what played"
    );

    test.click("audio.play");
    let streams = test.sound().streams();
    assert_eq!(
        streams.len(),
        2,
        "the new track plays on a stream of its own"
    );
    assert_eq!(streams[1].samples, decoded(500));
}
