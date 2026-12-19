use super::*;

#[test]
fn nothing_is_read_or_hooked_until_something_is_picked() {
    let desktop = FakeDesktop::new();
    desktop.add(window(1, "one"));
    desktop.add(window(2, "two"));
    desktop.monitors.borrow_mut().push(monitor(
        1,
        "\\\\.\\DISPLAY1",
        Rect::new(0, 0, 1920, 1080),
        true,
    ));
    let mut model = Model::new();
    model.update(&desktop, &[]);
    model.update(
        &desktop,
        &[
            Event::Tick,
            Event::Created(Handle(1)),
            Event::DisplaysChanged,
            Event::DesktopSwitched,
        ],
    );
    assert!(model.snapshot().entries.is_empty());
    assert_eq!(desktop.listings.get(), 0, "no window is listed");
    assert_eq!(desktop.monitor_listings.get(), 0, "no monitor is listed");
    assert!(
        desktop.reads.borrow().is_empty(),
        "nothing of a window is read"
    );
    assert_eq!(desktop.process_reads.get(), 0);
    assert!(!model.watching());
    let scope = Scope {
        everything: model.listing(),
        foreground: false,
        cursor: model.watching(),
        processes: model.processes(),
    };
    assert!(scope.hooks().is_empty(), "and nothing is hooked");
}
