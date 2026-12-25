use crate::record::Recording;
use beui_runner::renderer::Capture;
use std::time::Instant;

#[test]
fn a_recording_takes_only_the_pictures_of_frames_drawn_anew_after_its_first() {
    let dir = std::env::temp_dir().join(format!("beui-recording-{}", std::process::id()));
    let start = Instant::now();
    let mut recording = Recording::start(dir.clone(), start).unwrap();
    let shows = |grey| Capture {
        width: 8,
        height: 8,
        rgba: [grey, grey, grey, 255].repeat(64),
    };
    let frame = |recording: &mut Recording, drawn: bool, grey: u8| {
        recording.framed(start, false, 1.0);
        let wants = recording.wants(drawn);
        if wants {
            recording.captured(&shows(grey));
        }
        wants
    };
    assert!(
        frame(&mut recording, false, 0),
        "the picture the frames are compared with"
    );
    assert!(!frame(&mut recording, false, 0), "nothing was drawn");
    assert!(frame(&mut recording, true, 255));
    assert!(!frame(&mut recording, false, 255));
    let said = recording.stop();
    assert!(
        said.starts_with("recorded 4 frames, 2 of them changing what shows"),
        "{said}"
    );
    let log = std::fs::read_to_string(dir.join("frames.tsv")).unwrap();
    let kept: Vec<&str> = log
        .lines()
        .skip(1)
        .filter_map(|line| line.split('\t').next())
        .collect();
    assert_eq!(kept, ["0", "-", "1", "-"], "a frame not taken has its line");
    std::fs::remove_dir_all(dir).unwrap();
}
