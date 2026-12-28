use super::*;

use be_sdk_api::blocks::BlockSubject;
use be_sdk_beui::LiveExt;

/// What a memo reads is followed until it runs again and reads it no more: reading it again in
/// each run keeps the one watch.
#[test]
fn a_block_is_followed_only_while_something_reads_it() {
    let mut test = BeuiTest::<ChildRoot>::editing(Uuid::new_v4());
    let (first, second) = (Uuid::new_v4(), Uuid::new_v4());
    let host = test.host().clone();
    let _root = RootScope::new();
    let shown = create_signal(Some(first));
    let runs = create_signal(0);
    let history = create_memo(move || {
        runs.track();
        host.history(shown.get()?).read()
    });
    let mut followed = |block: Uuid| {
        history.get_untracked();
        test.run();
        let watches = test.block_watches();
        let of_block = |(_, subject): &&(_, BlockSubject)| *subject == BlockSubject::History(block);
        watches.iter().find(of_block).map(|(op, _)| *op)
    };

    let watch = followed(first);
    assert!(watch.is_some(), "it is read, so it is followed");
    runs.set(1);
    assert_eq!(followed(first), watch, "read again, it keeps its watch");

    shown.set(Some(second));
    assert_eq!(followed(first), None, "nothing reads it any more");
    assert!(followed(second).is_some());
    shown.set(None);
    assert_eq!(followed(second), None);
}
