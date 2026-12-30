use super::*;

#[test]
fn android_is_asked_only_while_the_launcher_is_seen() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.deploy("one", &[(APP_APK, b"the app")]);
    });
    phone.test.tap(button(App::Host, "install"));
    phone.model.seen(false);
    phone.until(|model| matches!(stage(model), Some(Stage::Waiting(_))));
    assert!(phone.asked.try_recv().is_err());

    phone.model.seen(true);
    phone.asked();

    // The person left before the question came, which Android then does not show.
    phone.model.seen(false);
    phone.hear(Event::Apps(apps::Event::Unasked(phone.questions)));
    assert!(phone.asked.try_recv().is_err());
    phone.model.seen(true);
    phone.asked();

    // One that was not shown is asked at once if the launcher is seen again by now, but only once.
    let unasked = Event::Apps(apps::Event::Unasked(phone.questions));
    phone.hear(unasked);
    phone.asked();
    phone.hear(Event::Apps(apps::Event::Unasked(phone.questions - 1)));
    phone.test.settle();
    assert!(phone.asked.try_recv().is_err());

    // Android may never say that the person turned away from its question, so it can be asked again.
    phone.test.tap(button(App::Host, "install"));
    phone.asked();

    phone.answer(Answer::Declined);
    assert_eq!(phone.model.apps.work.get_untracked(), None);
    assert_eq!(phone.model.apps.problem.get_untracked(), None);
    assert!(phone.test.shown(&button(App::Host, "install")));

    phone.test.tap(button(App::Host, "install"));
    phone.asked();
    let failed = Answer::Failed("INSTALL_FAILED_INSUFFICIENT_STORAGE".to_owned());
    phone.answer(failed);
    let problem = phone.model.apps.problem.get_untracked();
    let (_, problem) = problem.expect("the launcher says why");
    assert!(
        problem.ends_with("INSTALL_FAILED_INSUFFICIENT_STORAGE"),
        "{problem}"
    );
}
