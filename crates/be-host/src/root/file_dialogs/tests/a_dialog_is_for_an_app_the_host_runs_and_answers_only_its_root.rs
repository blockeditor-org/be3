use std::cell::RefCell;
use std::rc::Rc;

use super::*;

fn pick(app: Option<&str>, id: u64) -> FileAsk {
    FileAsk {
        id,
        app: app.map(str::to_owned),
        kind: FileAskKind::Pick(be_sdk_api::ops::encode(&FileFilter::default())),
    }
}

/// A file dialog a root asks for an editor opens only for an app the host runs in the root's
/// instance it named (`FileAsk::app`), one for none refused at once; and its answer reaches only
/// the root it was asked for, never the next, which counts its asks anew.
#[test]
fn a_dialog_is_for_an_app_the_host_runs_and_answers_only_its_root() {
    let dialogs = FileDialogs::default();
    let opened: Rc<RefCell<Vec<Box<dyn FnOnce(FilePick)>>>> = Rc::default();
    let pick_with = |opened: &Rc<RefCell<Vec<Box<dyn FnOnce(FilePick)>>>>| {
        let opened = Rc::clone(opened);
        move |_: FileFilter, deliver: Box<dyn FnOnce(FilePick)>| opened.borrow_mut().push(deliver)
    };
    let no_save = |_: SavedFile, _: Box<dyn FnOnce(FileSave) + Send>| panic!("no save is asked");

    dialogs.ask(
        1,
        vec![pick(None, 1), pick(Some("be3.text"), 2)],
        pick_with(&opened),
        no_save,
    );
    assert_eq!(opened.borrow().len(), 1, "only the app's dialog opens");
    let refused: FilePick = Err(NO_APP.to_owned());
    assert_eq!(
        dialogs.answered(1),
        [(1, be_sdk_api::ops::encode(&refused))],
        "the one for no app the host runs refused at once"
    );

    // The root that asked stops before the person picks: the next root (2) asks its own first.
    let deliver = opened.borrow_mut().pop().expect("the app's dialog");
    deliver(Ok(None));
    assert!(
        dialogs.answered(2).is_empty(),
        "not the next root's to hear"
    );
    dialogs.ask(
        2,
        vec![pick(Some("be3.text"), 2)],
        pick_with(&opened),
        no_save,
    );
    let deliver = opened.borrow_mut().pop().expect("the next root's dialog");
    deliver(Ok(None));
    let picked: FilePick = Ok(None);
    assert_eq!(dialogs.answered(2), [(2, be_sdk_api::ops::encode(&picked))]);
}
