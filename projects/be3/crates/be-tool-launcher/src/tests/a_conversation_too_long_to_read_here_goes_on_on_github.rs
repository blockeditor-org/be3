use super::*;
use beui_host::native::testing::Target;

#[test]
fn a_conversation_too_long_to_read_here_goes_on_on_github() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
        let issues = "https://api.github.com/repos/blockeditor-org/be3/issues/412/timeline";
        for page in 1..=5 {
            let event = json!({ "event": "closed", "actor": { "login": "ada" } });
            let url = format!("{issues}?per_page=100&page={page}");
            network.answer(&url, 200, json!(vec![event; 100]).to_string());
        }
        let pulls = "https://api.github.com/repos/blockeditor-org/be3/pulls/412/comments";
        network.answer(&format!("{pulls}?per_page=100"), 200, "[]");
    });
    phone.model.select(412);
    let Some(Opened::PullRequest(opened)) = phone.model.opened.get_untracked() else {
        panic!("it opens");
    };
    let timeline = phone.model.timeline(&opened);
    phone.until(|_| timeline.get() != Loaded::Loading);
    let Loaded::Ready(entries) = timeline.get_untracked() else {
        panic!("it was read");
    };
    assert_eq!(entries.len(), 502);
    assert_eq!(entries.last(), Some(&Entry::More(opened.url.clone())));
    phone.test.settle();
    phone.test.tap(Target::text("Button \"Open on GitHub\""));
    let window = phone.test.simulation().expect("a simulated window");
    assert_eq!(window.opened, [opened.url]);
}
