use super::*;

#[test]
fn the_pickable_list_keeps_its_ids_kinds_and_titles() {
    let listed = pickable(&[
        be_host_win32::Pickable {
            id: 4,
            kind: EntryKind::Display,
            title: "DELL U2720Q".to_owned(),
            program_id: String::new(),
        },
        be_host_win32::Pickable {
            id: 9,
            kind: EntryKind::Window,
            title: "Notes".to_owned(),
            program_id: "Microsoft.WindowsNotepad".to_owned(),
        },
    ]);
    assert_eq!(
        listed,
        [
            PickableWindow {
                id: 4,
                kind: WindowKind::Display,
                title: "DELL U2720Q".to_owned(),
                program_id: String::new(),
            },
            PickableWindow {
                id: 9,
                kind: WindowKind::Window,
                title: "Notes".to_owned(),
                program_id: "Microsoft.WindowsNotepad".to_owned(),
            },
        ]
    );
}
