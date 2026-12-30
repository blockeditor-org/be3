use super::*;

#[test]
fn an_answer_about_an_earlier_question_changes_nothing() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.deploy("one", &[(APP_APK, b"the app")]);
    });
    phone.test.tap(button(App::Host, "install"));
    phone.asked();
    let earlier = phone.questions;
    phone.test.tap(button(App::Host, "install"));
    phone.asked();

    // Android says that the session is over which the launcher abandoned to ask again.
    for answer in [Answer::Declined, Answer::Failed("abandoned".to_owned())] {
        phone.hear(Event::Apps(apps::Event::Answered(earlier, answer)));
    }
    assert!(matches!(
        untrack(|| stage(phone.model)),
        Some(Stage::Installing(_))
    ));
    assert_eq!(phone.model.apps.problem.get_untracked(), None);
    phone.answer(Answer::Declined);
    assert_eq!(phone.model.apps.work.get_untracked(), None);
}
