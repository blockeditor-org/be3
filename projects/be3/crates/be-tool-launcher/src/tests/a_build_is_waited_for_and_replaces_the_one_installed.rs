use super::*;

#[test]
fn a_build_is_waited_for_and_replaces_the_one_installed() {
    let build = App::Build.package();
    let mut phone = Phone::start(PHONE, |network, android| {
        network.answer(OPEN, 200, some_pull_requests());
        let main = format!("{API}/commits?sha=main&per_page=50");
        network.answer(&main, 200, some_commits());
        android.hold(build, b"an old build");
    });
    phone.press("launcher.branch.main");
    phone.until(|model| matches!(model.commits("main").get(), Loaded::Ready(_)));
    let note = phone.test.label("launcher.note");
    assert!(note.ends_with("whose data is deleted."), "{note}");

    phone.model.builds.unlock("the key");
    phone.press("launcher.commit.0123456");
    phone.told(Ok(Status {
        position: Some(2),
        ..status(BuildState::Queued, "")
    }));
    let caption = |phone: &Phone| phone.test.label("launcher.build.caption");
    assert_eq!(caption(&phone), "Waiting for 2 other builds");
    let log = "Building 0123456789abcdef\nBuild ID: 9d1c\nCommands: 6346 (cached: 6120)\n";
    phone.told(Ok(status(BuildState::Running, log)));
    phone.press("launcher.build.log");
    phone.test.snapshot("a_build_that_is_waited_for");

    // Leaving breaks the connection, and coming back asks again from where the log was.
    let finished = published(&phone.network, b"the new build");
    phone.network.build(COMMIT, log.len() as u64, &finished);
    phone.model.seen(false);
    phone.model.seen(true);
    let closed = "the connection was closed".to_owned();
    phone.told(Err(builds::Trouble::Other(closed)));
    assert_eq!(phone.removed(), build);
    assert!(phone.asked.try_recv().is_err(), "the old one goes first");

    phone.android.packages.lock().unwrap().clear();
    phone.answer(Answer::Done);
    assert_eq!(phone.asked(), b"the new build");
    phone.android.hold(build, b"the new build");
    phone.answer(Answer::Done);
    phone.until(|model| stage(model).is_none());
    assert_eq!(caption(&phone), "Installed");
    phone.press("launcher.commit.0123456");
    assert_eq!(*phone.android.opened.lock().unwrap(), [build]);
}
