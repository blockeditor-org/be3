use std::cell::RefCell;
use std::rc::Rc;

use super::*;

/// An editor that asks the platform again and again fills no queue: a second pick or save is
/// refused as it is asked (`ONE_AT_A_TIME`), a link or a copy takes the place of its last not
/// yet taken, and past `MAX_SERVICE_REQUESTS` the oldest asks go, a dialog among them refused
/// (`TOO_MANY`). One that closes has its dialog answered as cancelled, asked or taken.
#[test]
fn an_editor_that_floods_its_host_fills_no_queue() {
    let services = Services::default();
    let flooding = EditorInstanceId(1);
    let heard: Rc<RefCell<Vec<StoredPick>>> = Rc::default();
    let hear = || {
        let heard = Rc::clone(&heard);
        Box::new(move |picked: StoredPick| heard.borrow_mut().push(picked))
    };
    for at in 0..10_000 {
        services.open_link(flooding, &format!("https://example.com/{at}"));
        services.pick(flooding, FileFilter::default(), waits(), hear());
    }
    assert_eq!(
        heard.borrow().len(),
        9_999,
        "every pick but the first refused as asked"
    );
    assert!(
        heard
            .borrow()
            .iter()
            .all(|picked| *picked == Err(ONE_AT_A_TIME.to_owned()))
    );
    let asked = services.take(usize::MAX);
    assert_eq!(asked.len(), 2, "its one pick and its last link");
    assert!(matches!(&asked[1].2, Asked::OpenLink(url) if url.ends_with("/9999")));

    // Many editors, each within its own bound, are bounded together.
    for editor in 0..(MAX_SERVICE_REQUESTS as u64 + 10) {
        services.open_link(EditorInstanceId(100 + editor), "https://example.com");
    }
    services.pick(EditorInstanceId(7), FileFilter::default(), waits(), hear());
    for editor in 0..(MAX_SERVICE_REQUESTS as u64) {
        services.open_link(EditorInstanceId(1_000 + editor), "https://example.com");
    }
    let asked = services.take(usize::MAX);
    assert_eq!(asked.len(), MAX_SERVICE_REQUESTS);
    assert!(
        asked
            .iter()
            .all(|(_, editor, _)| !(100..1_000).contains(&editor.0)),
        "the oldest went"
    );
    assert!(
        asked
            .iter()
            .any(|(_, editor, asked)| editor.0 == 7 && matches!(asked, Asked::PickFile(_))),
        "the pick stays"
    );

    // An editor that closes: its pick asked and not yet taken, or taken and not answered.
    let closing = EditorInstanceId(2);
    services.pick(closing, FileFilter::default(), waits(), hear());
    heard.borrow_mut().clear();
    services.closed(closing);
    assert_eq!(
        *heard.borrow(),
        [Ok(None)],
        "cancelled before the root took it"
    );
    services.pick(closing, FileFilter::default(), waits(), hear());
    assert_eq!(services.take(usize::MAX).len(), 1);
    services.closed(closing);
    assert_eq!(*heard.borrow(), [Ok(None), Ok(None)], "and after");
}
