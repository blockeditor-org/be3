use super::*;

#[test]
fn a_picked_windows_dialog_on_another_of_its_threads_shows_with_it() {
    let desktop = FakeDesktop::new();
    let explorer = window(1, "Downloads");
    desktop.add(explorer.clone());
    desktop.add(RawWindow {
        thread_id: 3000,
        ..window(5, "Documents")
    });
    let mut model = Model::new();
    pick(&mut model, &desktop, "Downloads");
    model.update(&desktop, &[]);

    let dialog = |handle: u64, thread: u32, title: &str| RawWindow {
        thread_id: thread,
        style: Style {
            dialog_frame: true,
            ..Style::default()
        },
        ..owned(handle, &explorer, title)
    };
    desktop.add(dialog(2, 2000, "Replace or skip files"));
    model.update(&desktop, &[Event::Created(Handle(2))]);
    assert_eq!(
        titles(&model.snapshot()),
        ["Downloads", "Replace or skip files"],
        "a dialog its process opens on another thread is found from the process's events"
    );

    let unrelated = RawWindow {
        process_id: explorer.process_id,
        thread_id: 2000,
        ..window(6, "Another Explorer window")
    };
    desktop.add(unrelated);
    model.update(&desktop, &[Event::Created(Handle(6))]);
    assert_eq!(
        titles(&model.snapshot()),
        ["Downloads", "Replace or skip files"],
        "but a window of the same process that is not owned by what was picked stays out"
    );
}
