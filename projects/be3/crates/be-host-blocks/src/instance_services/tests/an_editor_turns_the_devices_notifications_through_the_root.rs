use std::cell::RefCell;
use std::rc::Rc;

use super::*;

/// An editor of the stack's instance turning this device's notifications on or off (Settings'
/// push switch) asks its root, whose host's platform does it: the switch reaches the root in
/// order with what else was asked, its answer reaches the editor, and it holds no file dialog of
/// the editor's, whose pick goes on waiting; one whose editor closed is answered that it did.
#[test]
fn an_editor_turns_the_devices_notifications_through_the_root() {
    let services = Services::default();
    let (one, two) = (EditorInstanceId(1), EditorInstanceId(2));
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let hear = |what: &'static str| {
        let heard = Rc::clone(&heard);
        Box::new(move |set: Result<(), String>| heard.borrow_mut().push(format!("{what} {set:?}")))
    };
    services.pick(one, FileFilter::default(), waits(), Box::new(|_| {}));
    services.set_push_device(one, true, hear("on"));
    services.set_push_device(two, false, hear("off"));

    let asked = services.take(usize::MAX);
    let kinds: Vec<_> = asked
        .iter()
        .map(|(_, editor, asked)| match asked {
            Asked::PickFile(_) => format!("{} picks", editor.0),
            asked => format!("{} {asked:?}", editor.0),
        })
        .collect();
    assert_eq!(
        kinds,
        ["1 picks", "1 SetPushDevice(true)", "2 SetPushDevice(false)"],
        "each switch is asked of the root, beside the pick"
    );

    let id = |on: bool| {
        asked
            .iter()
            .find(|(_, _, asked)| *asked == Asked::SetPushDevice(on))
            .map(|(id, _, _)| *id)
            .expect("asked")
    };
    services.answer_push(id(true), Ok(()));
    assert_eq!(
        *heard.borrow(),
        ["on Ok(())"],
        "the root's answer reaches the editor"
    );
    services.pick(one, FileFilter::default(), waits(), Box::new(|_| {}));
    assert!(
        services.take(usize::MAX).is_empty(),
        "the switch held no dialog: the editor's pick still waits, and another is refused"
    );

    services.closed(two);
    assert_eq!(
        heard.borrow().last().map(String::as_str),
        Some("off Err(\"its editor closed\")"),
        "a switch whose editor closed is answered that it did"
    );
}
