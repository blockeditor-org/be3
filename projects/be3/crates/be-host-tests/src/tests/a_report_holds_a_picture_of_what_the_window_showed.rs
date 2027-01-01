use std::io::Read as _;

use super::*;

#[test]
fn a_report_holds_a_picture_of_what_the_window_showed() {
    let mut host = HostTest::start(Options {
        reports: true,
        gpu: true,
        ..Options::default()
    });
    host.click("#file-tree.files > #file-tree.filter");
    host.type_text("a filter");
    host.run(&["tap", "#reports.mark"]);
    host.wait("Marked ");
    let (width, height, shown) = host.shot();
    host.click("#reports.open");
    host.wait("#reports.save");
    host.snapshot("a_report_holds_a_picture_of_what_the_window_showed_listed");
    host.run(&["resize", "390x800"]);
    host.snapshot("a_report_holds_a_picture_of_what_the_window_showed_listed_on_a_phone");
    host.click("#reports.save");
    let zip = std::env::temp_dir().join(format!("pictures-{}.zip", std::process::id()));
    host.run(&["save", &zip.to_string_lossy()]);
    host.wait("#reports.saved.keep");
    let mut saved = zip::ZipArchive::new(std::fs::File::open(&zip).expect("the zip is saved"))
        .expect("it is a zip");
    let name = saved
        .file_names()
        .find(|name| name.ends_with("/picture.png"))
        .expect("the report has a picture")
        .to_owned();
    let mut png = Vec::new();
    saved
        .by_name(&name)
        .expect("it is there")
        .read_to_end(&mut png)
        .expect("it is read");
    std::fs::remove_file(&zip).expect("the zip goes");
    let picture = image::load_from_memory(&png)
        .expect("it is a png")
        .to_rgba8();
    assert_eq!(picture.dimensions(), (width, height));
    // Under the strip, which says by now that the moment was marked, and but for a blinking caret.
    let under = (width * 20 * 4) as usize;
    let pairs = picture.as_raw()[under..]
        .chunks(4)
        .zip(shown[under..].chunks(4));
    let differ = pairs
        .filter(|(kept, shown)| kept[..3] != shown[..3])
        .count();
    assert!(differ < 200, "{differ} pixels differ");
    host.click("#reports.saved.keep");
    host.click("#reports.back");
    host.wait("#reports.mark");
    host.snapshot("a_report_holds_a_picture_of_what_the_window_showed_strip_on_a_phone");
    host.close();
}
