use serde_json::Value;

use super::*;

#[test]
fn only_the_jobs_that_matter_are_waited_for() {
    let job = |name: &str, status: &str, conclusion: Option<&str>| {
        serde_json::json!({
            "id": 6,
            "html_url": "https://ci/6",
            "name": name,
            "status": status,
            "conclusion": conclusion,
        })
    };
    let verdict = |jobs: &[Value]| github::verdict(&serde_json::json!({ "jobs": jobs })).unwrap();
    let failed = job("ci", "completed", Some("failure"));
    let summary = job("comment the pull request summary", "in_progress", None);

    assert_eq!(verdict(&[job("ci", "in_progress", None)]), Check::Pending);
    let passed = job("ci", "completed", Some("success"));
    assert_eq!(verdict(&[passed, summary.clone()]), Check::Passed);
    let pushing = job("push autofixes", "in_progress", None);
    assert_eq!(verdict(&[failed.clone(), pushing]), Check::Pending);
    assert_eq!(
        verdict(&[failed.clone(), summary.clone()]),
        Check::Pending,
        "the job is not listed yet"
    );
    let pushed = job("push autofixes", "completed", Some("success"));
    let failure = Failure {
        job: 6,
        url: "https://ci/6".to_owned(),
    };
    assert_eq!(verdict(&[failed, summary, pushed]), Check::Failed(failure));
}
