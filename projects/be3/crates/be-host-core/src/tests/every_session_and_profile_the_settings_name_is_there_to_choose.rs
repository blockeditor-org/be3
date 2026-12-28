use super::*;

/// The sessions and the profile a device left for others are among those to choose from once it
/// starts again, by their names, though it opens only the ones in use.
#[test]
fn every_session_and_profile_the_settings_name_is_there_to_choose() {
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let mut core = started(&data, "Desk".to_owned());
    // Counted by the names of the next.
    opens(&mut core, |view| {
        view.sessions.sessions.len() == 1 && view.sessions.profiles.len() == 1
    });
    let mut in_use = |command, profile: &str, session: &str| {
        core.ask(command);
        opens(&mut core, |view| {
            let area = &view.sessions;
            let profiles = area.profiles.iter().filter(|it| it.current);
            let sessions = area.sessions.iter().filter(|it| it.current);
            view.settings.is_some()
                && profiles.map(|it| &it.name).eq([profile])
                && sessions.map(|it| &it.name).eq([session])
        })
    };
    let editor = *be_sdk_manifest::WORKSPACE_EDITOR.as_bytes();
    in_use(CoreCommand::NewSession(editor), "Desk", "Session 2");
    in_use(CoreCommand::NewProfile, "Profile 2", "Session 2");
    be_host_stack::flush_and_send();
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);

    let mut core = started(&data, "Desk".to_owned());
    opens(&mut core, |view| {
        let sessions = view.sessions.sessions.iter().map(|it| it.name.as_str());
        let profiles = view.sessions.profiles.iter().map(|it| it.name.as_str());
        sessions.eq(["Desk", "Session 2"]) && profiles.eq(["Desk", "Profile 2"])
    });
    let _ = std::fs::remove_dir_all(&data);
}
