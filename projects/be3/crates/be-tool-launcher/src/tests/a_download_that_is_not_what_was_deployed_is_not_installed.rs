use super::*;

#[test]
fn a_download_that_is_not_what_was_deployed_is_not_installed() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
        network.deploy("one", &[(APP_APK, b"the app")]);
        let url = format!("{MIRROR}/data/one/app/{APP_APK}");
        network.answer(&url, 200, "another");
    });
    phone.test.tap(button(App::Host, "install"));
    phone.until(|model| stage(model).is_none());
    let problem = phone.model.apps.problem.get_untracked();
    let (app, problem) = problem.expect("the launcher says that it failed");
    assert_eq!(app, App::Host);
    assert!(problem.contains(&sha256(b"another")), "{problem}");
    assert!(phone.asked.try_recv().is_err());

    // The same with what a person sees most: no network halfway.
    let work = Work::downloading(App::Host, &large(APP_APK));
    phone.model.apps.work.set(Some(work));
    phone.hear(Event::Apps(apps::Event::Downloaded(Err(
        "be3.pfg.pw stopped answering.".to_owned(),
    ))));
    phone.test.snapshot("a_download_that_failed");
    assert!(phone.test.shown(&button(App::Host, "install")));
}
