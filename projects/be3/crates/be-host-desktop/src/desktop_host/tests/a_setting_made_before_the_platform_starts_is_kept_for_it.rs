use super::*;

/// The Linux host applies `settings()` to its compositor when it starts, so what be-host
/// configured before then (the input devices are set up first) is not lost.
#[test]
fn a_setting_made_before_the_platform_starts_is_kept_for_it() {
    configure(|desktop| desktop.primary_selection = true);
    configure(|desktop| desktop.owned = true);
    assert_eq!(
        settings(),
        DesktopSettings {
            owned: true,
            primary_selection: true,
        },
        "each change keeps the others"
    );
}
