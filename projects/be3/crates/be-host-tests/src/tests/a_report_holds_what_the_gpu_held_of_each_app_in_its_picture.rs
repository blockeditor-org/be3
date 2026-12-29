use std::io::Read as _;

use be_host_recorder::Archive;

use super::*;

/// The text app's texture as it lay on the gpu at the mark is what the window showed in its place.
#[test]
fn a_report_holds_what_the_gpu_held_of_each_app_in_its_picture() {
    let mut host = HostTest::start(Options {
        reports: true,
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes of the day");
    host.run(&["tap", "#reports.mark"]);
    host.wait("Marked ");
    host.click("#reports.open");
    host.click("#reports.save");
    let zip = std::env::temp_dir().join(format!("textures-{}.zip", std::process::id()));
    host.run(&["save", &zip.to_string_lossy()]);
    host.wait("#reports.saved.keep");
    let saved = std::fs::read(&zip).expect("the zip is saved");
    std::fs::remove_file(&zip).expect("the zip goes");
    host.close();

    let mut archive = Archive::open(saved.clone()).unwrap();
    let report = archive.reports().unwrap().remove(0);
    let about = report.about.unwrap();
    let mut files = zip::ZipArchive::new(std::io::Cursor::new(saved)).expect("it is a zip");
    let mut picture = |name: &str| {
        let mut png = Vec::new();
        let mut file = files.by_name(&format!("{}/{name}", report.id)).unwrap();
        file.read_to_end(&mut png).expect("it is read");
        image::load_from_memory(&png)
            .expect("it is a png")
            .to_rgba8()
    };
    let window = picture("picture.png");
    let guests: Vec<_> = about.apps.iter().map(|app| app.guest.as_str()).collect();
    let text = about.apps.iter().find(|app| app.guest == "be3.text");
    let text = text.unwrap_or_else(|| panic!("only {guests:?} are there"));
    assert!(about.recordings.iter().any(|of| of.path == text.path));
    let held = picture(&text.file);
    let [place] = text.places.as_slice() else {
        panic!("it shows once: {:?}", text.places);
    };
    let [xx, xy, yx, yy, x, y] = place.matrix;
    assert_eq!([xx, xy, yx, yy], [1.0, 0.0, 0.0, 1.0], "pixel for pixel");
    let [left, top, right, bottom] = place.clip.map(|edge| edge as u32);
    let mut colors = std::collections::BTreeSet::new();
    let mut differ = 0;
    for (across, down) in (top..bottom).flat_map(|down| (left..right).map(move |at| (at, down))) {
        let held = held.get_pixel(across, down).0;
        let shown = window.get_pixel(across + x as u32, down + y as u32).0;
        colors.insert(held);
        differ += usize::from(held[..3] != shown[..3]);
    }
    assert!(colors.len() > 10, "what was typed is in it");
    assert_eq!(differ, 0, "the window shows it as it is");
}
