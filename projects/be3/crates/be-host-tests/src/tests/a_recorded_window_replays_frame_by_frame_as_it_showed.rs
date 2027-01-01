use be_host_recorder::{Archive, frames};
use be_tool_replay::Modules;
use beui_paint_snapshot::Snapshot;

use super::*;

/// A tool bar carried across its canvas, whose app draws late (`present late`): each frame the
/// window showed meanwhile comes out of its recording as the gpu drew it, in order, its app's
/// picture the one that frame had and not the one its app had drawn by then.
#[test]
fn a_recorded_window_replays_frame_by_frame_as_it_showed() {
    let mut host = HostTest::start(Options {
        reports: true,
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    let grip = host.place("#infinite-canvas.dock.grip");
    host.run(&["settle"]);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    let (x, y) = (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0);
    let down = format!("0={x},{y}");
    let steps = [
        &["--no-settle", "touch", "down", &down][..],
        &["--no-settle", "touch", "move", "0=1060,400"],
        &["--no-settle", "touch", "move", "0=700,600"],
        &["--no-settle", "touch", "up"],
    ];
    let mut shots = Vec::new();
    for step in steps {
        host.run(step);
        shots.extend((0..3).map(|_| Shot::of(&mut host, 1100.0)));
    }
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.run(&["tap", "#reports.mark"]);
    host.wait("Reports (1)");
    host.click("#reports.open");
    host.click("#reports.save");
    let zip = std::env::temp_dir().join(format!("frames-{}.zip", std::process::id()));
    host.run(&["save", &zip.to_string_lossy()]);
    host.wait("#reports.saved.delete");

    let bundle = be_lib_build_id::bundle_directories().expect("the test names its bundle");
    let modules = Modules::of("", bundle);
    let mut archive = Archive::open(std::fs::read(&zip).expect("the zip is saved")).unwrap();
    std::fs::remove_file(&zip).expect("the zip goes");
    let about = archive.reports().unwrap().remove(0).about.unwrap();
    let guests = about.recordings;
    let listed = be_tool_replay::places(&mut archive, &guests).unwrap();
    let marked: Vec<&String> = listed.iter().flat_map(|seen| &seen.marked).collect();
    assert!(marked.is_empty(), "nothing jumped: {marked:#?}");

    let root = guests.iter().find(|guest| guest.path.is_empty()).unwrap();
    let frames = frames(&archive.recording(root).unwrap().recording).unwrap();
    assert_eq!(listed.len(), frames.len());
    let canvas = guests
        .iter()
        .find(|guest| guest.guest == "be3.infinite-canvas");
    let canvas = canvas.expect("the app is in it").path[0];
    // While its app drew late the window showed an older picture of it, and its latest in the end.
    let held = frames.iter().filter_map(|frame| {
        let mut layers = frame.layers.iter();
        let shows = layers.find(|layer| layer.surface.instance() == Some(canvas));
        shows.map(|layer| layer.held)
    });
    let held: Vec<bool> = held.collect();
    assert!(held.contains(&true), "none shows an older one: {held:?}");
    assert_eq!(held.last(), Some(&false), "it never caught up: {held:?}");
    let first = frames.iter().find(|frame| {
        let mut layers = frame.layers.iter();
        layers.any(|layer| layer.surface.instance() == Some(canvas))
    });
    let between = (
        first.expect("a frame shows the canvas").at,
        frames[frames.len() - 1].at,
    );
    let mut replayed = Vec::new();
    let missing = be_tool_replay::shown(&mut archive, &guests, &modules, between, |pictured| {
        let picture = beui_paint_raster::render(&Snapshot::of_painting(pictured.painting)?, 0)?;
        replayed.push((pictured.number, picture));
        Ok(())
    });
    assert_eq!(missing.unwrap(), Vec::<String>::new());

    // The strip above the root is in no recording. One pixel in 13 is compared, spread over it all.
    let under = (0.0, 20.0, 1100.0, 700.0);
    let differ = |shot: &Shot, picture: &image::RgbaImage| {
        let pixels = picture.pixels().map(|pixel| pixel.0);
        let pairs = shot.within(under).zip(pixels).step_by(13);
        pairs
            .filter(|(one, other)| apart(*one, *other) > 80)
            .count()
    };
    let mut later = replayed.iter().peekable();
    let mut matched = Vec::new();
    for (at, shot) in shots.iter().enumerate() {
        let mut nearest = usize::MAX;
        // A frame that changed nothing is not recorded: it is the one before.
        while let Some((number, picture)) = later.peek() {
            let differs = differ(shot, picture);
            nearest = nearest.min(differs);
            if differs == 0 {
                matched.push(*number);
                break;
            }
            later.next();
        }
        assert!(
            later.peek().is_some(),
            "shot {at} is none of the frames replayed after {matched:?}: {nearest} of its pixels differ at least"
        );
    }
    matched.dedup();
    assert!(matched.len() > 4, "the window changed: {matched:?}");
    host.close();
}
