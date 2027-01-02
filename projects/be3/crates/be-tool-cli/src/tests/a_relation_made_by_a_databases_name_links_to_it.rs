use be_type_database::database_view::{DatabaseView, DatabaseViewContent};

use super::*;

/// `add-column --links` finds the database by its name, or by that of a view of it, and `fields`
/// of each database says which others link to it.
#[tokio::test]
async fn a_relation_made_by_a_databases_name_links_to_it() {
    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    let board = board(&tracker).await;
    let projects = tracker.find_database("Projects").await.unwrap();
    let workspace = tracker.find("Tracker", |_| true).await.unwrap().id;
    let view = Uuid::now_v7();
    let peer = tracker.peer();
    peer.create_block(
        view,
        DatabaseViewContent::CONTENT_TYPE,
        BlockParent::Block(workspace),
        &BlockMetadata::named("Open projects"),
        false,
    )
    .await
    .unwrap();
    let shown = DatabaseViewContent::new(&DatabaseView {
        database: Some(projects.into()),
        ..DatabaseView::default()
    });
    peer.save(view, &shown, None).await.unwrap();
    // One of a database's name that shows none is passed over.
    let empty = Uuid::now_v7();
    peer.create_block(
        empty,
        DatabaseViewContent::CONTENT_TYPE,
        BlockParent::Block(workspace),
        &BlockMetadata::named("Open projects"),
        false,
    )
    .await
    .unwrap();
    let settings = an_agent_given(&harness, &tracker, workspace).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let issues = format!("Issues ({})", crate::blocks::short_of(board.database));
    let projects = format!("Projects ({})", crate::blocks::short_of(projects));

    let blocked = [
        "Issues",
        "add-column",
        "Blocked by",
        "relation",
        "--links",
        "issues",
        "--multiple",
        "--inverse",
        "Blocking",
    ];
    let fields = be.run(&blocked, "").await.printed();
    for line in [
        format!("Blocked by\trows of {issues}, shown there as Blocking"),
        format!("Blocking\trows of {issues} whose Blocked by links here"),
    ] {
        assert!(fields.lines().any(|said| said == line), "{line}: {fields}");
    }
    let again = be.run(&blocked, "").await;
    assert_eq!(again.code, Some(1), "{again:?}");
    assert!(
        again.complained.contains("already has a column"),
        "{again:?}"
    );

    let mut roadmap = blocked;
    roadmap[2] = "Roadmap";
    roadmap[8] = "Planned";
    roadmap[5] = "Open projects";
    let fields = be.run(&roadmap, "").await.printed();
    let line = format!("Roadmap\trows of {projects}, shown there as Planned");
    assert!(fields.lines().any(|said| said == line), "{fields}");
    let view = view.to_string();
    let view = view.as_str();
    for target in ["Projects", view] {
        assert_eq!(
            be.run(&[target, "fields"], "").await.printed(),
            format!("Name\ttext, the title\nPlanned\trows of {issues} whose Roadmap links here\n"),
        );
    }

    roadmap[2] = "Elsewhere";
    roadmap[5] = "Nothing like this";
    let refused = be.run(&roadmap, "").await;
    assert_eq!(refused.code, Some(1), "{refused:?}");
    assert!(
        refused.complained.contains("no database is called"),
        "{refused:?}"
    );

    let unlinked = ["Issues", "add-column", "Elsewhere", "relation"];
    let unknown = ["Issues", "add-column", "Elsewhere", "picture"];
    for (wrong, why) in [
        (unlinked, "needs --links DATABASE"),
        (unknown, "picture is not a column type"),
    ] {
        let refused = be.run(&wrong, "").await;
        assert_eq!(refused.code, Some(1), "{refused:?}");
        assert!(refused.complained.contains(why), "{refused:?}");
    }
    let size = ["Issues", "add-column", "Size", "enum", "--options", "S, M,"];
    be.run(&size, "").await.printed();
    let notes = ["Issues", "add-column", "Notes", "text"];
    let fields = be.run(&notes, "").await.printed();
    for line in ["Size\tone of S (gray), M (gray)", "Notes\ttext"] {
        assert!(fields.lines().any(|said| said == line), "{line}: {fields}");
    }
    assert!(!fields.contains("Elsewhere"), "{fields}");

    for alone in [&[view][..], &[view, "--json"]] {
        let rows = be.run(alone, "").await.printed();
        assert!(rows.contains("Launch"), "{rows}");
        assert_eq!(rows.starts_with('['), alone.len() == 2, "{rows}");
    }
    assert_eq!(
        be.run(&[&empty.to_string()], "").await.printed().trim(),
        "nothing here"
    );
    harness.stop().await;
}
