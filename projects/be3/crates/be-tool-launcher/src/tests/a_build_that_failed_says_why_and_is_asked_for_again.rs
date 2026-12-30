use super::*;

#[test]
fn a_build_that_failed_says_why_and_is_asked_for_again() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
        let failed = Status {
            error: Some("scripts/buck failed (exit status: 3)".to_owned()),
            ..status(
                BuildState::Failed,
                "Building\nerror[E0308]: mismatched types\n",
            )
        };
        network.build(COMMIT, 0, &failed);
    });
    let title = "fix: a sheet is thrown at the finger's speed";
    phone.model.builds.unlock("the key");
    phone.model.builds.install(COMMIT, title);
    let failed = |model: Model| matches!(model.builds.progress.get(), Some(Progress::Failed(_)));
    phone.until(failed);
    phone.test.snapshot("a_build_that_failed");

    let why = "only commits on a branch of the repository are built".to_owned();
    let url = format!("{SERVICE}/{COMMIT}");
    let refused = json!({ "error": why });
    phone.network.answer(&url, 422, refused.to_string());
    phone.press("launcher.build.again");
    phone.until(failed);
    let said = phone.model.builds.progress.get_untracked();
    assert_eq!(said, Some(Progress::Failed(why)));

    let unreached = "The build service could not read the repository.".to_owned();
    let answer = json!({ "error": unreached });
    phone.network.answer(&url, 503, answer.to_string());
    phone.press("launcher.build.again");
    phone.until(|model| matches!(model.builds.progress.get(), Some(Progress::Lost(_))));
    let said = phone.model.builds.progress.get_untracked();
    assert_eq!(said, Some(Progress::Lost(unreached)));
    phone.test.snapshot("a_build_that_could_not_be_asked_for");

    let built = published(&phone.network, b"a build");
    phone.network.build(COMMIT, 0, &built);
    phone.press("launcher.build.again");
    assert_eq!(phone.asked(), b"a build");
}
