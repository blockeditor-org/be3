use be_host_recorder::{Archive, Header};
use be_tool_replay::Modules;
use beui_paint_snapshot::Snapshot;

use super::{
    a_long_run_replays_from_copies_of_its_guests_memories_and_none_holds_a_secret::copied, *,
};

/// The root and the apps of its window, each replayed from its own recording, paint together what
/// the live window painted under the strip, and describe it, wherever their recordings begin; an
/// app that is not recorded leaves a box and is named.
#[test]
fn a_recorded_window_replays_whole_as_it_showed() {
    for copies in [false, true] {
        let mut host = HostTest::start(Options {
            reports: true,
            copies,
            ..Options::default()
        });
        add_to_my_files(&mut host, "Text");
        host.click("#text.surface");
        host.type_text("Notes of day 0");
        host.key("enter");
        if copies {
            copied(&mut host, &["root"]);
        }
        host.key("ctrl+a");
        // While drive holds the clock, the root hears an app only with its next frame.
        host.run(&["clock", "run"]);
        host.run(&["leave"]);
        host.crop("0,20,1100,700");
        let painted = host.paint();
        host.run(&["tap", "#reports.mark"]);
        // What says so goes away by the clock.
        host.wait("Reports (1)");
        host.click("#reports.open");
        host.click("#reports.save");
        let zip = std::env::temp_dir().join(format!("window-{}.zip", std::process::id()));
        host.run(&["save", &zip.to_string_lossy()]);
        host.wait("#reports.saved.delete");

        let bundle = be_lib_build_id::bundle_directories().expect("the test names its bundle");
        let modules = Modules::of("", bundle);
        let mut archive = Archive::open(std::fs::read(&zip).expect("the zip is saved")).unwrap();
        std::fs::remove_file(&zip).expect("the zip goes");
        let mut guests = archive
            .reports()
            .unwrap()
            .remove(0)
            .about
            .unwrap()
            .recordings;
        let root = guests.iter().find(|guest| guest.path.is_empty()).unwrap();
        let root = Header::read(&archive.recording(root).unwrap().recording).unwrap();
        assert_eq!(
            root.from.is_some(),
            copies,
            "it begins with a copy or the root"
        );
        let shown = be_tool_replay::window(&mut archive, &guests, &modules, None).unwrap();
        assert!(shown.missing.is_empty(), "{:?}", shown.missing);
        let replayed = Snapshot::of_painting(shown.painting).unwrap();
        if let Some(difference) = beui_paint_snapshot::difference(&painted, &replayed) {
            host.fail(&difference.description);
        }
        assert!(shown.tree.contains("Notes of day 0"), "{}", shown.tree);

        let text = guests.iter_mut().find(|guest| guest.guest == "be3.text");
        text.expect("the app is in it").files.clear();
        let without = be_tool_replay::window(&mut archive, &guests, &modules, None).unwrap();
        assert!(
            without.missing[0].starts_with("be3.text: be3.text was not recorded"),
            "{:?}",
            without.missing
        );
        host.close();
    }
}
