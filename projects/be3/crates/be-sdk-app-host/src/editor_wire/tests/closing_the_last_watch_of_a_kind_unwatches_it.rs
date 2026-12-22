use be_sdk_api::{RoleWatch, Watched};

use super::*;

#[test]
fn closing_the_last_watch_of_a_kind_unwatches_it() {
    let mut holding = Holding::new();
    let first = holding.under(RoleWatch::open);
    let second = holding.under(RoleWatch::open);
    holding.exchange();
    holding.heard.clear();

    holding.guest.enter(|| drop(first));
    holding.exchange();
    assert!(
        holding.heard.is_empty(),
        "another watch of the kind is still open: {:?}",
        holding.heard
    );

    holding.guest.enter(|| drop(second));
    holding.exchange();
    assert!(
        matches!(holding.heard.as_slice(), [EditorHeard::Unwatch(open)] if *open == RoleWatch::OPEN),
        "{:?}",
        holding.heard
    );
}
