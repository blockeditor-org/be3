use serde_json::json;

use super::*;
use crate::cli::{Statuses, pull_request, row_ids};

#[tokio::test]
async fn a_pull_request_moves_the_rows_it_names() {
    assert_eq!(
        row_ids("claude/be-7k3q2m-fix\nFixes BE-ABCDEF and be-7K3Q2M, not BE-12 or X-1234567"),
        ["BE-7K3Q2M", "BE-ABCDEF"]
    );

    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    let board = board(&tracker).await;
    let (_, review) = SchemaField::add_option(board.status, "In review");
    edit_table(&tracker, board.database, &review).await;
    let made = tracker
        .create(board.database, "Fix the login", &[], Body::Keep)
        .await
        .unwrap();
    let projects = tracker.find_database("Projects").await.unwrap();
    let launch = tracker.list(projects, &[]).await.unwrap()[0].id.clone();
    let statuses = Statuses {
        field: "Status".into(),
        review: "In review".into(),
        done: Some("Done".into()),
    };
    let event = |action: &str, merged: bool| {
        json!({
            "action": action,
            "pull_request": {
                "html_url": "https://github.com/example/repo/pull/7",
                "title": "Fix the login",
                "body": format!("Fixes {} for {launch}.", made.id),
                "head": {"ref": "claude/fix-login"},
                "merged": merged,
                "draft": false,
            },
        })
    };

    let said = pull_request(&tracker, board.database, &event("opened", false), &statuses)
        .await
        .unwrap();
    assert_eq!(
        said,
        [format!("{}: Status is now In review", made.id)],
        "a row of another database is left alone"
    );
    let opened = tracker.show(board.database, &made.id).await.unwrap();
    assert_eq!(
        pairs(&opened),
        [("Status".to_owned(), "In review".to_owned())]
    );
    assert_eq!(
        opened.body.as_deref(),
        Some("Pull request: https://github.com/example/repo/pull/7\n")
    );

    pull_request(
        &tracker,
        board.database,
        &event("reopened", false),
        &statuses,
    )
    .await
    .unwrap();
    pull_request(&tracker, board.database, &event("closed", true), &statuses)
        .await
        .unwrap();
    let merged = tracker.show(board.database, &made.id).await.unwrap();
    assert_eq!(pairs(&merged), [("Status".to_owned(), "Done".to_owned())]);
    assert_eq!(merged.body, opened.body, "the link is added once");
    harness.stop().await;
}
