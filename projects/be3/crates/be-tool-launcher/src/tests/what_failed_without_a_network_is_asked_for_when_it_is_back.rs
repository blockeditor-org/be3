use super::*;

#[test]
fn what_failed_without_a_network_is_asked_for_when_it_is_back() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(LIVE, 502, "");
        network.answer(OPEN, 502, "");
    });
    phone.network.deploy("one", &[(APP_APK, b"the app")]);
    phone.network.answer(OPEN, 200, some_pull_requests());
    phone.model.reconnected();
    phone.until(|model| {
        model.listing.get() == Loaded::Ready(()) && model.apps.download(App::Host).is_some()
    });
    phone.model.reconnected();
    phone.test.settle();
    assert_eq!(
        phone.network.asked(LIVE),
        2,
        "what is known is not asked for"
    );
    assert_eq!(phone.network.asked(OPEN), 2);
}
