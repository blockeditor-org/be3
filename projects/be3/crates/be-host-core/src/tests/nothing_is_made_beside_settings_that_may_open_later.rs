use super::*;

/// One of the account's settings blocks was written by a newer build, and the other, which opens,
/// names nothing for this device: the first may, so the page says why no session shows, and no
/// profile or session is made in the other.
#[test]
fn nothing_is_made_beside_settings_that_may_open_later() {
    let harness = be_host_testing::Harness::start();
    let (account, data) = local();
    let mut core = started(&data, String::new());
    let newer = settings_of(&mut core);
    stopped_over(core, &harness, &data, &account, newer, &Newer);
    let other = Uuid::now_v7();
    saved(
        &harness,
        &data,
        &account,
        other,
        &be_block::SettingsContent::default(),
    );

    let mut core = started(&data, String::new());
    let read = || be_host_stack::content(other).is_some();
    let view = opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_))) && read()
    });
    let Some(Opening::Failed(failure)) = view.opening else {
        unreachable!()
    };
    assert_eq!(failure.why, NotOpened::Settings, "{}", failure.detail);
    // What a step makes is in the graph once the stack took it.
    core.step(&mut |_, _| false);
    be_host_stack::flush_and_send();
    core.step(&mut |_, _| false);
    assert_eq!(core.showing(), None);
    let inside = be_host_stack::Query::Children(other);
    assert!(be_host_stack::query(inside).is_empty(), "nothing was made");
    let _ = std::fs::remove_dir_all(&data);
}
