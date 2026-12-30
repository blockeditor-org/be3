use super::*;

#[test]
fn github_is_asked_for_the_list_once_until_it_is_old() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
    });
    phone.model.seen(false);
    phone.model.seen(true);
    assert_eq!(
        phone.network.asked(OPEN),
        1,
        "coming back at once asks nothing"
    );

    phone
        .network
        .answer(OPEN, 403, r#"{"message":"API rate limit exceeded"}"#);
    phone.model.asked.set(now() - DAY);
    phone.model.seen(true);
    phone.until(|model| matches!(model.listing.get(), Loaded::Failed(_)));
    assert_eq!(phone.network.asked(OPEN), 2, "coming back later asks again");
    let Loaded::Failed(error) = phone.model.listing.get_untracked() else {
        unreachable!();
    };
    assert!(error.contains("60 requests an hour"), "{error}");
    assert!(
        phone.test.shown("launcher.pull_request.412"),
        "what was listed stays"
    );
}
