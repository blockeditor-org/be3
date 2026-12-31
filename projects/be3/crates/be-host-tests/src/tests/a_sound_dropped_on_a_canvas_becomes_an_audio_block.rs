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
fn a_sound_dropped_on_a_canvas_becomes_an_audio_block() {
    // A file dropped on a canvas becomes a block of the type the host's types say takes it,
    // by its name and first bytes: a WAV an Audio block, whose player a double-click on its card opens.
    let folder = std::env::temp_dir().join(format!("be3-dropped-sound-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the sound it drops");
    let file = folder.join("Quiet.wav");
    std::fs::write(&file, silence()).expect("the test writes the sound it drops");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    let canvas = host.place("#infinite-canvas.canvas");
    let (x, y) = (canvas.0 + canvas.2 / 2.0, canvas.1 + canvas.3 / 2.0);
    host.run(&["grab", &path]);
    host.run(&["drop", &format!("{x:.0},{y:.0}")]);
    host.run(&["settle"]);
    host.double_click("GenericContainer #infinite-canvas.entity.");
    host.wait("#audio.play");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
