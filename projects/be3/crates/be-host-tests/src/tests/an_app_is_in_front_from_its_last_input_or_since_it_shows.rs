use be_host_recorder::Archive;

use super::*;

/// Of the guests of each report, the one in front is the app the person last did something in, or
/// that was given another screen to show: that of the file a click opened, though the files heard
/// the click, the files once a key moves in them, and the app that is typed in, though the pointer
/// then goes over the files.
#[test]
fn an_app_is_in_front_from_its_last_input_or_since_it_shows() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.click("TreeItem \"Canvas\"");
    host.wait("Tab \"Canvas\" selected");
    host.run(&["settle"]);
    host.run(&["tap", "#reports.mark"]);
    host.wait("Marked ");
    host.key("Home");
    host.run(&["settle"]);
    host.run(&["tap", "#reports.mark"]);
    host.wait("Reports (2)");
    host.double_click("TreeItem \"Text\"");
    host.wait("MultilineTextInput focused");
    host.type_text("Typed");
    let (x, y, width, height) = host.place("TreeItem \"Canvas\"");
    for across in [0.4, 0.6] {
        let to = format!("{},{}", x + width * across, y + height / 2.0);
        host.run(&["move", &to]);
    }
    host.run(&["settle"]);
    host.run(&["tap", "#reports.mark"]);
    host.wait("Reports (3)");
    host.click("#reports.open");
    host.click("#reports.save");
    let zip = std::env::temp_dir().join(format!("in-front-{}.zip", std::process::id()));
    host.run(&["save", &zip.to_string_lossy()]);
    host.wait("#reports.saved.delete");
    host.close();

    let mut archive = Archive::open(std::fs::read(&zip).expect("the zip is saved")).unwrap();
    std::fs::remove_file(&zip).expect("the zip goes");
    let front = archive.reports().unwrap().into_iter().map(|report| {
        let recordings = report.about.unwrap().recordings.into_iter();
        let apps = recordings.filter(|guest| guest.front.is_some());
        apps.max_by_key(|guest| guest.front).unwrap().guest
    });
    assert_eq!(
        front.collect::<Vec<_>>(),
        ["be3.infinite-canvas", "be3.file-tree", "be3.text"]
    );
}
