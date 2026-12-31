use be_wasm_stack_api::{Comparing, CoreWait};

use super::*;

/// The account to attach to does not open while its server is not reached: its page says so rather
/// than show anything of it, and Cancel opens the local account again, on the next run as well.
#[test]
fn an_attach_without_its_server_says_so_and_is_cancelled() {
    let _clock = be_host_stack::testing::waits_on_the_clock();
    let mut harness = be_host_testing::Harness::start();
    let (_, data) = local();
    online_beside(&harness, &data);
    harness.stop_server();

    let mut core = started(&data, "Desk".to_owned());
    let settings = settings_of(&mut core);
    core.ask(CoreCommand::AttachAccount);
    let choosing = |view: &CoreView| view.waits_for == Some(CoreWait::Account);
    let key = opens(&mut core, choosing).accounts[0].key.clone();
    core.ask(CoreCommand::OpenAccount(key));
    opens(&mut core, |view| {
        assert_eq!(view.settings, None, "nothing of it shows");
        let attaching = view.attaching.as_ref().map(|it| &it.comparing);
        view.waits_for == Some(CoreWait::Attach)
            && matches!(attaching, Some(Comparing::Failed(_) | Comparing::Offline))
    });

    core.ask(CoreCommand::CancelAttach);
    assert_eq!(settings_of(&mut core), settings);
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let mut core = started(&data, "Desk".to_owned());
    assert_eq!(settings_of(&mut core), settings);
    core.stop();
    be_host_stack::stop_and_wait();
    let _ = std::fs::remove_dir_all(&data);
}
