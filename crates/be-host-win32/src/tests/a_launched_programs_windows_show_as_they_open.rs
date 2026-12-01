use super::*;

#[test]
fn a_launched_programs_windows_show_as_they_open() {
    let desktop = FakeDesktop::new();
    desktop.add(window(5, "someone else's"));
    let mut model = Model::new();
    model.launched(Launch {
        process_id: Some(101),
        started: Some(0),
        program: Some("Paint".to_owned()),
        command: vec!["C:\\Windows\\mspaint.exe".to_owned()],
        launch: Some(4),
        target: None,
    });
    assert!(model.watching());
    assert_eq!(
        model.processes(),
        [101].into(),
        "its process is hooked before it opens a window"
    );

    desktop.add(window(1, "Paint"));
    model.update(&desktop, &[Event::Created(Handle(1))]);
    let snapshot = model.snapshot();
    assert_eq!(
        titles(&snapshot),
        ["Paint"],
        "its window shows, and no other"
    );
    assert_eq!(snapshot.entries[0].origin.launch, Some(4));
    assert_eq!(
        desktop.listings.get(),
        0,
        "found from its own events, not by listing"
    );

    desktop.add(RawWindow {
        process_id: 101,
        thread_id: 1001,
        ..window(9, "Paint, second window")
    });
    model.update(&desktop, &[Event::Shown(Handle(9))]);
    assert_eq!(titles(&model.snapshot()), ["Paint", "Paint, second window"]);

    let second = model.snapshot().entries[1].id;
    model.unpick(second);
    model.update(&desktop, &[Event::Moved(Handle(9))]);
    assert_eq!(
        titles(&model.snapshot()),
        ["Paint"],
        "a launched window unpicked goes and is not picked again"
    );
}
