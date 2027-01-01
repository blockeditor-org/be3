use super::*;

#[test]
fn only_cis_run_on_the_batchs_own_pull_request_counts() {
    let run = |id: u64, head: u64| {
        serde_json::json!({
            "id": id,
            "repository": { "id": 1 },
            "head_repository": { "id": head },
        })
    };
    let gone = serde_json::json!({
        "id": 5,
        "repository": { "id": 1 },
        "head_repository": null,
    });
    let runs = serde_json::json!({ "workflow_runs": [run(2, 1), run(3, 1), run(4, 9), gone] });
    assert_eq!(github::own_run(&runs).unwrap()["id"], 3);
    let forks = serde_json::json!({ "workflow_runs": [run(4, 9)] });
    assert_eq!(github::own_run(&forks), None);
}
