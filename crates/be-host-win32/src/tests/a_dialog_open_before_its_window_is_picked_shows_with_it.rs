use super::*;

#[test]
fn a_dialog_open_before_its_window_is_picked_shows_with_it() {
    let desktop = FakeDesktop::new();
    let word = window(1, "Report.docx");
    desktop.add(word.clone());
    desktop.add(RawWindow {
        thread_id: 2000,
        style: Style {
            dialog_frame: true,
            ..Style::default()
        },
        ..owned(2, &word, "Save As")
    });
    let mut model = Model::new();
    pick(&mut model, &desktop, "Report.docx");
    model.update(&desktop, &[]);
    assert_eq!(
        titles(&model.snapshot()),
        ["Report.docx", "Save As"],
        "the picker's list says which other threads its process had windows on"
    );
}
