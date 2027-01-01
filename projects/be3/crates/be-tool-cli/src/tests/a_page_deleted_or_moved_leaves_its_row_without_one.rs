use super::*;

#[tokio::test]
async fn a_page_deleted_or_moved_leaves_its_row_without_one() {
    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    let board = board(&tracker).await;
    let elsewhere = workspace(tracker.peer(), "Elsewhere").await;
    for verb in ["delete".to_owned(), format!("move {elsewhere}")] {
        let body = Body::Replace("Steps.".to_owned());
        let row = tracker
            .create(board.database, "Paged", &[], body)
            .await
            .unwrap();
        let page = row.page.unwrap();
        run(&tracker, &format!("{page} {verb}")).await.unwrap();
        let shown = tracker.show(board.database, &row.id).await.unwrap();
        assert_eq!(shown.page, None, "{verb}");
        assert_eq!(shown.title, "Paged");

        let entry = tracker.entry(page).await.unwrap();
        let moved = entry.parent == BlockParent::Block(elsewhere);
        assert_eq!((entry.deleted, moved), (verb == "delete", verb != "delete"));
        if entry.deleted {
            let again = run(&tracker, &format!("{page} delete")).await.unwrap();
            assert!(again.contains("already deleted"), "{again}");
            let entry = tracker.entry(page).await.unwrap();
            assert_eq!(entry.parent, BlockParent::Block(board.database));
        }
        assert_eq!(tracker.text(page).await.unwrap(), "Steps.");
    }
    harness.stop().await;
}
