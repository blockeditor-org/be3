use super::*;

/// A WAV of a tenth of a second of silence: 16-bit mono at 8 kHz.
fn silence() -> Vec<u8> {
    let samples = 800u32;
    let data = samples * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(8000u32.to_le_bytes());
    wav.extend(16000u32.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav.resize(wav.len() + data as usize, 0);
    wav
}

#[test]
fn an_app_under_the_root_plays_sound_through_its_host() {
    // A new Audio block made from a picked sound and played: the audio editor tells its shell
    // to play it, the root relays that to its host (`host.play-audio`), whose player plays it
    // or says why it cannot, and how it plays comes back through the root to the editor's
    // status (`host.audio`, `stack.audio-status`), which shows Pause or the error. No test
    // machine is sure to have a sound device, so either one says the host heard it.
    let folder = std::env::temp_dir().join(format!("be3-sound-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the sound it picks");
    let file = folder.join("Quiet.wav");
    std::fs::write(&file, silence()).expect("the test writes the sound it picks");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    choose_type(&mut host, "Audio");
    host.wait("#creation.confirm");
    host.click("#audio.choose");
    host.run(&["upload", &path]);
    host.wait("Label value=\"Quiet.wav\"");
    host.click("#creation.confirm");
    host.gone("#creation.confirm");
    host.wait("TreeItem \"Quiet.wav\"");
    host.click("TreeItem \"Quiet.wav\"");
    host.wait("#audio.play");
    host.run(&["settle"]);
    assert!(
        !host.shown("#audio.error"),
        "nothing played yet, so nothing failed"
    );
    host.click("#audio.play");
    // How long the sound lasts the host's player says once it decoded it, which the editor
    // shows in place of `--:--`; one that cannot play says why.
    let mut position = String::new();
    let heard = (0..20).any(|_| {
        host.run(&["settle"]);
        let tree = host.tree();
        position = tree
            .lines()
            .find(|line| line.contains("#audio.position"))
            .unwrap_or_default()
            .to_owned();
        tree.contains("#audio.error") || !position.contains("--:--")
    });
    assert!(
        heard,
        "the editor hears from the host how its sound plays, or why it cannot: {position}"
    );
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
