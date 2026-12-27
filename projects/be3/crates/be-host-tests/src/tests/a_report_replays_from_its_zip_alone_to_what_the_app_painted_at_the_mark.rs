use be_host_recorder::{Archive, Marked, Step};
use be_tool_replay::Modules;
use be_wasm_ops::FrameHead;
use beui_paint_format::ScreenPaintings;

use super::*;

/// What the guest of `steps` last told its host that it paints.
fn told(steps: &[Step]) -> ScreenPaintings {
    let method = be_sdk_api::debug::paintings::METHODS[0].id;
    let (mut asked, mut told) = (None, None);
    for step in steps {
        for frame in &step.delivered {
            if let Ok(FrameHead::Start { op, method: of, .. }) = FrameHead::of(frame)
                && of == method
            {
                asked = Some(op);
            }
        }
        for frame in &step.sent {
            if let Ok((FrameHead::Complete { op, .. }, painted)) = FrameHead::split(frame)
                && Some(op) == asked
            {
                told = be_wasm_ops::decode::<Vec<u8>>(painted);
            }
        }
    }
    ScreenPaintings::decode(&told.expect("it was asked what it paints")).expect("it told")
}

/// Marked, then painted: what the app told the host it paints is what it tells the tool that has
/// only the file of the report and the modules.
#[test]
fn a_report_replays_from_its_zip_alone_to_what_the_app_painted_at_the_mark() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes of the day");
    host.key("ctrl+a");
    host.run(&["settle"]);
    host.run(&["tap", "#reports.mark"]);
    host.wait("Marked ");
    host.paint();
    // While drive holds the clock, the root hears an app only with its next frame.
    host.run(&["clock", "run"]);
    host.type_text("Another");
    host.run(&["tap", "#reports.mark"]);
    host.wait("Reports (2)");
    host.click("#reports.open");
    host.click("#reports.save");
    let zip = std::env::temp_dir().join(format!("replayed-{}.zip", std::process::id()));
    host.run(&["save", &zip.to_string_lossy()]);
    host.wait("#reports.saved.delete");
    let named = |name: &str| {
        let recordings = host.recordings();
        let of = recordings.into_iter().find(|(guest, _)| guest == name);
        of.expect("it is recorded").1
    };
    let later = named("be3.text");
    host.close();

    let bundle = be_lib_build_id::bundle_directories().expect("the test names its bundle");
    let modules = Modules::of("", bundle);
    let mut archive = Archive::open(std::fs::read(&zip).expect("the zip is saved")).unwrap();
    std::fs::remove_file(&zip).expect("the zip goes");
    let reports = archive.reports().unwrap();
    let [first, second] = reports.as_slice() else {
        panic!("both are saved");
    };
    let find = |report: &Marked, name: &str| {
        let guests = report.about.as_ref().unwrap().recordings.iter();
        guests.clone().find(|guest| guest.guest == name).cloned()
    };
    let text = find(first, "be3.text").expect("the app is in it");
    let recorded = &first.about.as_ref().unwrap().recordings;
    let front = recorded.iter().max_by_key(|guest| guest.input).unwrap();
    assert_eq!(
        front.guest, "be3.text",
        "the app typed in is the one in front"
    );
    let recording = archive.recording(&text).unwrap();
    assert_eq!(recording.cut, None);
    let recording = recording.recording;
    let mut said = String::new();
    let replayed = be_tool_replay::replay(recording.clone(), None, &modules, None, |line| {
        said.push_str(line);
        said.push('\n');
    });
    let replayed = replayed.unwrap();
    let live = be_tool_replay::replay(later, None, &modules, None, |_| ()).unwrap();
    assert!(
        replayed.steps.len() < live.steps.len(),
        "it ends at the mark"
    );
    assert!(
        replayed.painted.unwrap() == told(&live.steps),
        "it paints the same"
    );
    assert!(
        !said.contains("method 0x") && !said.contains("op 0x"),
        "{said}"
    );

    // The same module named as a changed one, up to its middle.
    let module = what_a_host_records_of_its_guests_replays_in_a_process_of_its_own::staged_module(
        be_host_recorder::Header::read(&recording).unwrap().module,
    );
    let middle = replayed.steps[replayed.steps.len() / 2].at;
    let changed = be_tool_replay::replay(recording, Some(module), &modules, Some(middle), |_| ());
    let changed = changed.unwrap().steps;
    let until = replayed.steps.iter().filter(|step| step.at <= middle);
    assert_eq!(changed.len(), until.count());

    let root = find(second, "root").expect("the root is in it");
    let root = archive.recording(&root).unwrap().recording;
    let root = be_tool_replay::replay(root, None, &modules, None, |_| ()).unwrap();
    assert!(!root.painted.unwrap().screens.is_empty(), "the root paints");
}
