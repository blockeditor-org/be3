use std::time::Duration;

use be_host_recorder::{Archive, Frame, frames};
use be_tool_replay::{Modules, Pictured};
use beui_paint_snapshot::Snapshot;

use super::*;

const BAR: &str = "#infinite-canvas.dock";

#[test]
fn a_recorded_window_replays_frame_by_frame_as_it_showed() {
    let mut host = HostTest::start(Options {
        reports: true,
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait(BAR);
    host.run(&["settle"]);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    let grip = host.place("#infinite-canvas.dock.grip");
    let (x, y) = (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0);
    let down = format!("0={x},{y}");
    let steps = [
        &["--no-settle", "touch", "down", &down][..],
        &["--no-settle", "touch", "move", "0=300,300"],
        &["--no-settle", "touch", "move", "0=1060,400"],
        &["--no-settle", "touch", "move", "0=700,600"],
        &["--no-settle", "touch", "up"],
    ];
    let mut painted = Vec::new();
    for step in steps {
        host.run(step);
        for _ in 0..6 {
            painted.push(Shot::of(&mut host, 1100.0));
        }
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
    for seen in &listed {
        eprintln!("{}", seen.said);
    }
    let mut replayed: Vec<(usize, image::RgbaImage)> = Vec::new();
    let root = guests.iter().find(|guest| guest.path.is_empty()).unwrap();
    let frames = frames(&archive.recording(root).unwrap().recording).unwrap();
    let canvas = guests.iter().find(|guest| guest.guest == "be3.infinite-canvas");
    let canvas = canvas.expect("the app is in it").path[0];
    let shows = |frame: &&Frame| {
        let mut layers = frame.layers.iter();
        layers.any(|layer| layer.surface.instance() == Some(canvas))
    };
    let first = frames.iter().find(shows).expect("a frame shows the canvas");
    let between = (first.at, Duration::MAX);
    let replaying = std::time::Instant::now();
    let missing = be_tool_replay::shown(&mut archive, &guests, &modules, between, |pictured| {
        let Pictured { number, painting, .. } = pictured;
        let picture = beui_paint_raster::render(&Snapshot::of_painting(painting)?, 0)?;
        picture.save(format!("/tmp/claude-0/s/221065196754/scratchpad/fr1/r{number:02}.png")).unwrap();
        replayed.push((number, picture));
        Ok(())
    });
    eprintln!("missing {:?} in {:?}", missing.unwrap(), replaying.elapsed());
    for (at, shot) in painted.iter().enumerate() {
        let under = (0.0, 20.0, 1100.0, 700.0);
        let raw: Vec<u8> = shot.pixels.iter().flatten().copied().collect();
        image::RgbaImage::from_raw(1100, 720, raw).unwrap().save(format!("/tmp/claude-0/s/221065196754/scratchpad/fr1/s{at:02}.png")).unwrap();
        let far = replayed.iter().map(|(number, picture)| {
            let pixels = picture.pixels().map(|pixel| pixel.0);
            let pairs = shot.within(under).zip(pixels).step_by(13);
            (pairs.filter(|(one, other)| apart(*one, *other) > 80).count(), *number)
        });
        let mut far: Vec<(usize, usize)> = far.collect();
        far.sort();
        eprintln!("painted {at}: {:?}", &far[..5]);
    }
    host.close();
}
