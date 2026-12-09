use super::*;

/// Under a root the host's writes to the settings it applies itself (cycling its theme) wait for
/// the root's shell's next frame, which applies them and sends them to the stack the root
/// reaches: through the root while it reaches the stack's instance, which holds them in the
/// account's layers; otherwise to the host's own stack.
#[test]
fn the_hosts_settings_writes_go_to_the_root_while_it_reaches_the_stacks_instance() {
    let state = HostStateStore::open(":memory:").expect("the host state opens");
    let mut core = HostCore::with_state(
        host_platform::Platform::new(state),
        AccountStore::open(":memory:").expect("the accounts open"),
    )
    .expect("the app starts");
    core.under_root = true;
    let theme = |core: &HostCore| {
        core.display
            .applied()
            .and_then(|settings| DisplaySettings::theme_setting().get(settings))
    };

    core.cycle_theme();
    assert_eq!(theme(&core), None, "the write waits for the root's frame");
    let mut handed = Vec::new();
    core.drain_display_writes(Some(&mut |writes| handed.push(writes)));
    assert_eq!(
        theme(&core),
        Some(beui::ThemeKind::Light),
        "the host applies what it handed the root at once, as its own stack would"
    );
    let [writes] = handed.as_slice() else {
        panic!("one write goes to the root, not {handed:?}");
    };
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

    core.cycle_theme();
    core.drain_display_writes(None);
    assert_eq!(
        theme(&core),
        Some(beui::ThemeKind::Dark),
        "reaching its own stack, the host applies it as the root's frame takes it"
    );
    assert!(core.display_writes.is_empty());
}
