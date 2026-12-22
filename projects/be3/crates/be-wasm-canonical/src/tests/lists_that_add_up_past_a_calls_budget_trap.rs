use super::*;

/// A call whose records point again and again at one range of the guest's memory.
#[test]
fn lists_that_add_up_past_a_calls_budget_trap() {
    let mut guest = Fake::new(64);
    guest.budget = Budget(100);
    assert_eq!(list(&mut guest, 0, 16, 4, 4).unwrap().len(), 64);
    assert_eq!(string(&mut guest, 0, 36).unwrap().len(), 36);
    let trap = string(&mut guest, 0, 1).unwrap_err();
    assert!(trap.contains("one call"), "{trap}");
}
