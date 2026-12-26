use super::*;

#[test]
fn a_window_that_minimizes_itself_counts_its_minimizes() {
    let desktop = FakeDesktop::new();
    desktop.add(RawWindow {
        minimized: true,
        ..window(1, "started minimized")
    });
    desktop.add(window(2, "paint"));
    let mut model = Model::new();
    update_all(&mut model, &desktop, &[]);
    let minimizes = |model: &Model| -> Vec<u64> {
        model
            .snapshot()
            .entries
            .iter()
            .map(|entry| entry.minimizes)
            .collect()
    };
    assert_eq!(
        minimizes(&model),
        [0, 0],
        "a window first seen minimized never minimized itself"
    );

    desktop.change(Handle(2), |window| window.minimized = true);
    update_all(&mut model, &desktop, &[Event::Minimized(Handle(2))]);
    update_all(&mut model, &desktop, &[]);
    assert_eq!(minimizes(&model), [0, 1], "it counts once per minimize");

    desktop.change(Handle(2), |window| window.minimized = false);
    update_all(&mut model, &desktop, &[Event::Restored(Handle(2))]);
    desktop.change(Handle(2), |window| window.minimized = true);
    update_all(&mut model, &desktop, &[Event::Minimized(Handle(2))]);
    assert_eq!(minimizes(&model), [0, 2]);
}
