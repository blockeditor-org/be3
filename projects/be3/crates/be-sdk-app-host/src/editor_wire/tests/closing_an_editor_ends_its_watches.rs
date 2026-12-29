use be_sdk_api::blocks::BlockSubject;
use be_sdk_api::blocks::guest::BlockWatch;
use be_sdk_api::ops::OpError;

use super::*;

#[test]
fn closing_an_editor_ends_its_watches() {
    let mut holding = Holding::new();

    let ended = Rc::new(RefCell::new(None));
    let told = Rc::clone(&ended);
    holding.under(|| {
        let watch = BlockWatch::new(BlockSubject::History(Uuid::from_bytes([7; 16])));
        spawn(async move {
            let answer = watch.next().await;
            *told.borrow_mut() = Some(answer.map(drop));
        });
    });
    holding.exchange();
    let watch = match holding.heard.as_slice() {
        [EditorHeard::Blocks(blocks::Call::BlockWatchNew { resource, subject })] => {
            assert_eq!(*subject, BlockSubject::History(Uuid::from_bytes([7; 16])));
            resource.op()
        }
        _ => panic!("the host never heard the watch open"),
    };
    assert_eq!(
        holding.wire.waiting(),
        [watch],
        "the guest waits on the watch"
    );
    holding.heard.clear();

    let held = holding.held.take();
    holding.guest.enter(|| drop(held));
    holding.exchange();

    assert!(
        holding
            .heard
            .iter()
            .any(|heard| matches!(heard, EditorHeard::Ended(op) if *op == watch)),
        "the host hears the editor's watch end with it"
    );
    assert!(
        holding.wire.waiting().is_empty(),
        "nothing waits on it any more"
    );
    assert_eq!(
        *ended.borrow(),
        Some(Err(OpError::Canceled)),
        "the guest's wait on the watch ends"
    );
}
