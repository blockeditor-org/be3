use super::*;

#[test]
fn a_picker_lists_only_while_open_and_shows_only_what_is_picked() {
    let desktop = FakeDesktop::new();
    desktop.add(window(1, "one"));
    desktop.add(window(2, "two"));
    desktop.add(RawWindow {
        process_id: OWN_PROCESS,
        ..window(3, "be-host")
    });
    desktop.monitors.borrow_mut().push(monitor(
        1,
        "\\\\.\\DISPLAY1",
        Rect::new(0, 0, 1920, 1080),
        true,
    ));
    let mut model = Model::new();
    assert!(!model.list(&desktop), "nothing lists without a picker");
    assert_eq!(desktop.listings.get(), 0);

    model.open_listing();
    assert!(model.list(&desktop));
    let listed: Vec<(EntryKind, String)> = model
        .pickable()
        .iter()
        .map(|pickable| (pickable.kind, pickable.title.clone()))
        .collect();
    assert_eq!(
        listed,
        [
            (EntryKind::Display, "Monitor \\\\.\\DISPLAY1".to_owned()),
            (EntryKind::Window, "one".to_owned()),
            (EntryKind::Window, "two".to_owned()),
        ],
        "displays then windows, never be-host's own"
    );
    assert_eq!(
        Scope {
            everything: model.listing(),
            ..Scope::default()
        }
        .hooks(),
        [Hook::Everything].into(),
        "an open picker keeps its list current from every window's events"
    );
    let two = model.pickable()[2].id;
    assert!(model.pick(two, Some(7)));
    model.close_listing();
    assert!(
        model.pickable().is_empty(),
        "closing the picker drops its list"
    );
    assert!(!model.pick(two, None), "and what it numbered");

    let listings = desktop.listings.get();
    model.update(&desktop, &[Event::Tick]);
    let snapshot = model.snapshot();
    assert_eq!(titles(&snapshot), ["two"], "only the window picked shows");
    assert_eq!(
        snapshot.entries[0].origin.launch,
        Some(7),
        "answering its launch"
    );
    assert_eq!(
        desktop.listings.get(),
        listings,
        "found by its thread, not by listing"
    );
    assert_eq!(model.processes(), [102].into());
    let scope = Scope {
        everything: model.listing(),
        foreground: false,
        cursor: model.watching(),
        processes: model.processes(),
    };
    assert_eq!(
        scope.hooks(),
        [Hook::Process(102), Hook::Cursor].into(),
        "hooked by its process alone, and by the cursor's moves, which name no window"
    );

    model.open_listing();
    model.list(&desktop);
    assert!(
        model
            .pickable()
            .iter()
            .all(|pickable| pickable.title != "two"),
        "what shows is not offered again"
    );
    model.close_listing();

    model.unpick(snapshot.entries[0].id);
    model.update(&desktop, &[]);
    assert!(model.snapshot().entries.is_empty(), "unpicked, it goes");
    assert!(model.processes().is_empty(), "with its hooks");
    assert!(!model.watching());
}
