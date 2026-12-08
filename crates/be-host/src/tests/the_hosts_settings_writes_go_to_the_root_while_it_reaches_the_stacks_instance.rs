use super::*;

/// The host's writes to the settings it applies itself (cycling its theme) go to the root while
/// it reaches the stack through its instance (`settings_through_root`), which applies them once
/// the instance holds them; otherwise to the host's own stack, applied at once.
#[test]
fn the_hosts_settings_writes_go_to_the_root_while_it_reaches_the_stacks_instance() {
    let state = HostStateStore::open(":memory:").expect("the host state opens");
    let mut core = HostCore::with_state(
        state,
        AccountStore::open(":memory:").expect("the accounts open"),
    )
    .expect("the app starts");
    let theme = |core: &HostCore| {
        core.display
            .applied()
            .and_then(|settings| DisplaySettings::theme_setting().get(settings))
    };

    core.settings_through_root = true;
    core.cycle_theme();
    assert_eq!(theme(&core), None, "the host applies nothing it handed the root");
    let handed = std::mem::take(&mut core.settings_for_root);
    let [(kind, writes)] = handed.as_slice() else {
        panic!("one kind's writes go to the root, not {handed:?}");
    };
    assert_eq!(*kind, be_wasm_root_api::SettingsKind::Display);
    let decoded =
        be_host_core::held_settings::decode_writes::<DisplaySettings>(writes.clone()).unwrap();
    let [(_, write)] = decoded.as_slice() else {
        panic!("one write goes to the root");
    };
    assert_eq!(
        DisplaySettings::theme_setting().get(&write.wanted),
        Some(beui::ThemeKind::Light),
        "the write cycles the theme from the system's to light"
    );

    core.settings_through_root = false;
    core.cycle_theme();
    assert_eq!(
        theme(&core),
        Some(beui::ThemeKind::Light),
        "through its own stack the host applies it at once"
    );
    assert!(core.settings_for_root.is_empty());
}
