use super::*;

/// What is typed goes past a restore that waits, which then replaces it: it waits for nothing in
/// the lane, though that holds its block.
#[test]
fn a_restore_waits_for_no_call() {
    let block = Uuid::from_u128(1);
    let mut served = Served::default();
    served.in_lane.set(1);
    served.versions.set(1);
    served.holding.borrow_mut().insert(block, 1);
    let ask = crate::calls::LoopAsk {
        after_order: true,
        ..crate::calls::LoopAsk::on("restore", block)
    };
    let restore = Command::Loop(ask, Box::new(|_| Box::pin(std::future::ready(()))));
    assert!(served.defer(restore).is_some());
}
