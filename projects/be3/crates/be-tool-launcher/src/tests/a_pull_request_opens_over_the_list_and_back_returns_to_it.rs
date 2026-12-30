use super::*;

#[test]
fn a_pull_request_opens_over_the_list_and_back_returns_to_it() {
    let api = "https://api.github.com/repos/blockeditor-org/be3";
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
        let events = json!([
            { "event": "committed", "sha": COMMIT, "message": "fix: a sheet is thrown at a speed" },
            { "event": "reviewed", "id": 7, "state": "approved", "user": { "login": "grace", "avatar_url": "" }, "body": "Feels right now.", "submitted_at": timestamp(now() - DAY) },
            { "event": "labeled", "actor": { "login": "ada" }, "label": { "name": "touch" }, "created_at": timestamp(now() - DAY) },
        ]);
        let timeline = format!("{api}/issues/412/timeline?per_page=100&page=1");
        network.answer(&timeline, 200, events.to_string());
        let comments = json!([{
            "pull_request_review_id": 7,
            "user": { "login": "grace" },
            "path": "crates/beui-components-unstyled/src/sheet.rs",
            "line": 41,
            "body": "Why 1200?"
        }]);
        let url = format!("{api}/pulls/412/comments?per_page=100");
        network.answer(&url, 200, comments.to_string());
        let mut png = std::io::Cursor::new(Vec::new());
        let picture = image::RgbImage::from_fn(240, 120, |x, _| image::Rgb([x as u8, 120, 200]));
        picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
        network.answer(
            "https://github.com/user-attachments/assets/sheet",
            200,
            png.into_inner(),
        );
        network.answer("https://avatars.githubusercontent.com/u/1?s=64", 404, "");
    });
    phone.test.tap("launcher.pull_request.412");
    phone.until(|model| {
        let Some(Opened::PullRequest(opened)) = model.opened.get() else {
            panic!("the pull request opened");
        };
        let picture = model
            .image("https://github.com/user-attachments/assets/sheet")
            .get();
        matches!(model.timeline(&opened).get(), Loaded::Ready(_)) && picture != Loaded::Loading
    });
    phone.test.snapshot("a_pull_request_being_read");

    phone.test.tap("launcher.back");
    phone.test.settle();
    assert_eq!(phone.model.opened.get_untracked(), None);
    assert!(phone.test.shown("launcher.pull_request.409"));

    phone.test.tap("launcher.pull_request.409");
    phone.test.settle();
    let Some(Opened::PullRequest(opened)) = phone.model.opened.get_untracked() else {
        panic!("another opens");
    };
    assert_eq!(opened.number, 409);
}
