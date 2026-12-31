use std::cell::RefCell;
use std::rc::Rc;

use super::*;

/// What an editor of the stack's instance asks of the platform goes to its root in order, and a
/// pick or save the root answers reaches the editor that asked: while one waits, another of the
/// same editor is refused, so a looping editor opens no pile of dialogs, and one that closes has
/// what waits answered as cancelled. One it no longer waits on holds up none.
#[test]
fn an_editor_waits_on_one_file_dialog_at_a_time() {
    let services = Services::default();
    let (one, two) = (EditorInstanceId(1), EditorInstanceId(2));
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let hear = |what: &'static str| {
        let heard = Rc::clone(&heard);
        Box::new(move |picked: StoredPick| heard.borrow_mut().push(format!("{what} {picked:?}")))
    };
    services.pick(one, FileFilter::default(), waits(), hear("first"));
    services.pick(one, FileFilter::default(), waits(), hear("again"));
    services.open_link(two, "https://example.com");
    let saved = Arc::new(Mutex::new(Vec::new()));
    let saving = Arc::clone(&saved);
    services.saver(two)(
        SavedFile {
            name: "notes.txt".to_owned(),
            mime_type: "text/plain".to_owned(),
            data: b"hello".to_vec(),
        },
        Box::new(move |save| saving.lock().unwrap().push(save)),
    );

    let asked = services.take(usize::MAX);
    let kinds: Vec<_> = asked
        .iter()
        .map(|(_, editor, asked)| match asked {
            Asked::PickFile(_) => format!("{} picks", editor.0),
            Asked::SaveFile(file) => format!("{} saves {}", editor.0, file.name),
            Asked::OpenLink(url) => format!("{} opens {url}", editor.0),
            Asked::Copy(_) => format!("{} copies", editor.0),
            Asked::SetPushDevice(on) => format!("{} sets notifications {on}", editor.0),
            Asked::KeepStorage(ask) => format!("{} asks whether storage is kept {ask}", editor.0),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "1 picks",
            "2 opens https://example.com",
            "2 saves notes.txt"
        ]
    );
    assert_eq!(
        *heard.borrow(),
        [format!(
            "again {:?}",
            StoredPick::Err(ONE_AT_A_TIME.to_owned())
        )],
        "the second pick of an editor that waits on one is refused"
    );

    let pick = asked
        .iter()
        .find(|(_, _, asked)| matches!(asked, Asked::PickFile(_)))
        .map(|(id, _, _)| *id)
        .expect("the pick is asked");
    let answer: StoredPick = Ok(None);
    assert!(services.answer(pick, &be_sdk_api::ops::encode(&answer)));
    assert!(
        !services.answer(pick, &be_sdk_api::ops::encode(&answer)),
        "answered once"
    );
    assert_eq!(heard.borrow().last(), Some(&format!("first {answer:?}")));
    services.pick(one, FileFilter::default(), waits(), hear("next"));
    assert_eq!(
        services.take(usize::MAX).len(),
        1,
        "once answered, the editor may pick again"
    );

    let left = Rc::new(std::cell::Cell::new(false));
    let withdrawn = Rc::clone(&left);
    let (three, withdrawn) = (EditorInstanceId(3), Box::new(move || withdrawn.get()));
    services.pick(three, FileFilter::default(), withdrawn, hear("withdrawn"));
    let [(old, ..)] = services.take(usize::MAX)[..] else {
        panic!("the pick is asked");
    };
    left.set(true);
    services.pick(three, FileFilter::default(), waits(), hear("instead"));
    assert_eq!(
        services.take(usize::MAX).len(),
        1,
        "it asks another at once"
    );
    assert!(!services.answer(old, &be_sdk_api::ops::encode(&answer)));
    assert!(
        !heard
            .borrow()
            .iter()
            .any(|heard| heard.starts_with("withdrawn")),
        "what is chosen in the dialog left open goes nowhere"
    );

    services.closed(two);
    assert_eq!(
        *saved.lock().unwrap(),
        [FileSave::Cancelled],
        "its editor closed"
    );
}
