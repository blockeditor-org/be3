use super::*;

#[test]
fn an_untried_fastest_default_falls_back_to_the_preferred_mode() {
    let mut guard = showing(gaming_monitor(), DisplayConfig::default());
    assert!(
        guard.asking(),
        "a monitor started at a fastest rate it never showed asks to keep it"
    );

    assert_eq!(
        guard.revert(),
        change(&DisplayConfig::default(), &saved(Some(slow())))
    );
    assert_eq!(guard.applied().display(MONITOR).mode, Some(slow()));
    assert!(!guard.asking(), "the fallback is remembered");
}
