use fleet::attaching::*;

use super::*;
use crate::attach::{NotAttached, PLACES};

/// A server that calls every place for the workspace made for My files taken is not asked for ever.
#[test]
fn an_attach_looks_for_a_free_place_only_so_often() {
    let mut device = Attaching::new();
    let bob = device.another("Bob");
    device.elsewhere(async |online| {
        make_own(online).await;
        text(online, "theirs", BlockParent::Block(unfiled(online))).await;
    });
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        text(local, "loose", BlockParent::Block(unfiled(local))).await;
        local.account()
    });
    let local = made.expect("a local account waits for no network");
    for time in 0..PLACES {
        device.plant(&bob, be_block::my_files(Uuid::from_u128(time), local));
    }
    let attached = device.run(async |accounts| accounts.attach_as(&[]).await);
    assert!(matches!(attached, Some(Err(NotAttached::NoPlace))));
}
