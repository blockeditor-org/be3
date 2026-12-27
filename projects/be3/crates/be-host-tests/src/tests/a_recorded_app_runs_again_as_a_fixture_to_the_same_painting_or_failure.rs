use be_host_recorder::Header;
use be_sim_host::fixture::Fixture;
use be_tool_replay::Modules;
use beui_paint_format::ScreenPaintings;

use super::*;

/// The counter, opened and counted below zero, on which it stops when it is opened again: as a
/// fixture, the one that was opened first paints what its replay does, and the last stops as it did.
#[test]
fn a_recorded_app_runs_again_as_a_fixture_to_the_same_painting_or_failure() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.expect_stops();
    add_to_my_files(&mut host, "Counter");
    host.click("#counter.decrement");
    host.wait("Label value=\"-1\" #counter.value");
    host.run(&["settle"]);
    let mut opened = host.recordings();
    opened.retain(|(guest, _)| guest == "be3.example-counter");
    host.click("Button \"Close tab\"");
    host.gone("#counter.decrement");
    host.click("TreeItem \"Counter\"");
    host.wait("Counter stopped 3 times showing this");
    let mut stopped = host.recordings();
    stopped.retain(|(guest, _)| guest == "be3.example-counter");
    host.close();

    let bundle = be_lib_build_id::bundle_directories().expect("the test names its bundle");
    let modules = Modules::of("", bundle);
    let run = |recording: &[u8]| {
        let module = Header::read(recording.to_vec()).unwrap().module;
        let module: String = module.iter().map(|byte| format!("{byte:02x}")).collect();
        let module = modules.find(&module).unwrap();
        let exported = be_tool_replay::fixture(recording.to_vec(), &modules, None).unwrap();
        let fixture = Fixture::parse(&exported.json()).unwrap();
        let ran = fixture.run(|host| {
            host.load_bytes_with_libraries(&module, |library| modules.find(library))
        });
        ran.unwrap()
    };

    let (_, opened) = opened.first().expect("it was recorded");
    let mut again = run(opened);
    assert_eq!((again.failure.as_deref(), again.unasked), (None, 0));
    let paintings = be_sdk_api::debug::paintings::METHODS[0].id;
    let painted: Vec<u8> = be_wasm_ops::decode(&again.ask(paintings).unwrap()).unwrap();
    let replayed = be_tool_replay::replay(opened.clone(), None, &modules, None, |_| ()).unwrap();
    assert!(ScreenPaintings::decode(&painted).unwrap() == replayed.painted.unwrap());

    let (_, stopped) = stopped.last().expect("it was recorded again");
    let failure = run(stopped).failure.expect("it stops as it did");
    assert!(
        failure.contains("a counter below zero stops its app"),
        "{failure}"
    );
}
