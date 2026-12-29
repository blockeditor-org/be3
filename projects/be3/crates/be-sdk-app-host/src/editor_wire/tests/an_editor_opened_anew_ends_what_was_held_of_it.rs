use be_sdk_api::blocks::BlockSubject;
use be_sdk_api::blocks::guest::BlockWatch;
use be_sdk_api::ops::OpError;

use super::*;

/// Asks what the editor opens as, whose answer it keeps.
fn reads(holding: &mut Holding) -> Rc<RefCell<Option<Result<Opening, OpError>>>> {
    let read = Rc::new(RefCell::new(None));
    let told = Rc::clone(&read);
    holding.under(|| {
        let opening = shell::opening();
        spawn(async move { *told.borrow_mut() = Some(opening.await) });
    });
    holding.exchange();
    read
}

/// An editor whose block opens another way (Join to View) is let go of at the serving end, which
/// ends every call under it, and is held anew by the app, over the same grant, to read what it
/// opens as now.
#[test]
fn an_editor_opened_anew_ends_what_was_held_of_it() {
    let mut holding = Holding::new();
    let read = reads(&mut holding);
    assert_eq!(*read.borrow(), None, "it has yet to be told");
    holding.wire.open(opening());
    holding.exchange();
    assert_eq!(*read.borrow(), Some(Ok(opening())));

    let ended = Rc::new(RefCell::new(None));
    let told = Rc::clone(&ended);
    let watch = holding.under(|| {
        let watch = Rc::new(BlockWatch::new(BlockSubject::History(Uuid::from_bytes(
            [7; 16],
        ))));
        let waiting = Rc::clone(&watch);
        spawn(async move { *told.borrow_mut() = Some(waiting.next().await.map(drop)) });
        watch
    });
    holding.exchange();
    let heard = holding.wire.end();
    assert!(
        matches!(heard.as_slice(), [EditorHeard::Ended(_)]),
        "{heard:?}"
    );
    holding.exchange();
    assert_eq!(*ended.borrow(), Some(Err(OpError::Canceled)));
    drop(watch);

    let held = holding.guest.enter(|| Held::new("editor".to_owned()));
    holding.held = Some(held);
    let read = reads(&mut holding);
    assert_eq!(*read.borrow(), None, "what it opened as before is no more");
    let anew = Opening {
        offers_share: false,
        ..opening()
    };
    holding.wire.open(anew.clone());
    holding.exchange();
    assert_eq!(*read.borrow(), Some(Ok(anew)));
}
