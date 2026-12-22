use super::*;

#[test]
fn reverting_a_mode_set_elsewhere_says_it_fell_back() {
    let mut guard = Guard::default();
    guard.take(saved(Some(small())));
    guard.set_screens(vec![gaming_monitor()]);

    assert_eq!(
        guard.revert(),
        Some(DisplayChange {
            from: saved(Some(small())).encode(),
            to: saved(Some(slow())).encode(),
            fallen_back: vec![MONITOR.to_owned()],
        }),
        "so the root can leave the mode other devices chose to them"
    );
    assert!(!guard.asking());
}
