use be_sdk_api::blocks::{BlockSubject, guest};
use be_sdk_api::ops::OpError;

use super::*;

#[test]
fn a_refused_watch_is_kept_no_longer() {
    let mut holding = Holding::new();
    let ended = Rc::new(RefCell::new(None));
    let told = Rc::clone(&ended);
    holding.under(|| {
        let mut watch = guest::watch(BlockSubject::Members);
        spawn(async move { *told.borrow_mut() = Some(next(&mut watch).await) });
    });
    holding.exchange();
    let Some(EditorHeard::Blocks(call)) = holding.heard.pop() else {
        panic!("the host hears of the watch");
    };
    assert_eq!(holding.wire.waiting(), [call.op()]);

    let (op, refused) = call.refuse(OpError::Denied);
    holding.wire.answer(op, refused);
    holding.exchange();
    assert_eq!(*ended.borrow(), Some(Err(OpError::Denied)));
    assert!(holding.wire.waiting().is_empty());
    assert!(holding.wire.resources.is_empty());
}
