use super::*;

#[test]
fn a_picked_window_closing_stops_watching_it() {
    let desktop = FakeDesktop::new();
    let one = window(1, "one");
    desktop.add(one.clone());
    desktop.add(owned(2, &one, "Save as"));
    desktop.change(Handle(2), |dialog| dialog.style.dialog_frame = true);
    let mut model = Model::new();
    pick(&mut model, &desktop, "one");
    model.update(&desktop, &[]);
    assert_eq!(
        titles(&model.snapshot()),
        ["one", "Save as"],
        "a picked window's dialog shows with it"
    );

    desktop.remove(Handle(1));
    desktop.remove(Handle(2));
    model.update(&desktop, &[Event::Destroyed(Handle(1))]);
    assert!(model.snapshot().entries.is_empty());
    assert!(model.processes().is_empty());
    assert!(!model.watching());
}
