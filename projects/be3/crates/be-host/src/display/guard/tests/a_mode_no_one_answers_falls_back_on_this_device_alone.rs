use super::*;

#[test]
fn a_mode_no_one_answers_falls_back_on_this_device_alone() {
    let mut guard = showing(gaming_monitor(), DisplayConfig::default());
    guard.keep();
    guard.take(saved(Some(small())));

    assert_eq!(
        guard.expire(),
        Some(DisplayChange {
            from: saved(Some(small())),
            to: saved(Some(fast())),
            fallen_back: vec![MONITOR.to_owned()],
        }),
        "the mode before it is this device's own, so the one chosen elsewhere stays there"
    );
    assert!(!guard.asking());
}
