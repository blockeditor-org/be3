use super::*;

#[test]
fn only_cis_run_on_the_batchs_own_pull_request_counts() {
    let run = |id: u64, repository: &str, branch: &str| {
        serde_json::json!({
            "id": id,
            "head_branch": branch,
            "head_repository": { "full_name": repository },
        })
    };
    let runs = serde_json::json!({ "workflow_runs": [
        run(1, "o/r", "factory/batch/7"),
        run(2, "O/r", "factory/batch/7"),
        run(3, "o/r", "another"),
        run(4, "fork/r", "factory/batch/7"),
        { "id": 5, "head_branch": "factory/batch/7", "head_repository": null },
    ] });
    let own = github::own_run(&runs, "o/r", "factory/batch/7").unwrap();
    assert_eq!(own["id"], 2);
    assert_eq!(github::own_run(&runs, "o/r", "factory/batch/8"), None);
}
