use super::*;

use be_type_database::database_view::{DatabaseView, DatabaseViewContent};

fn seed(editor: &mut Editor, view: Uuid, database: Uuid) {
    let seeded = editor.ask(|| {
        blocks::write_content(
            view.into_bytes(),
            DatabaseViewContent::CONTENT_TYPE.into_bytes(),
            DatabaseViewContent::new(&DatabaseView::of(database)).written(),
            false,
        )
    });
    assert_eq!(seeded.take(), Some(Ok(())));
}

/// An editor seeds the block it shows, which then references what its content names; a seed
/// after it changes nothing, as the block has content.
#[test]
fn a_database_view_given_content_references_its_database() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(DatabaseViewContent::CONTENT_TYPE);
    let (view, database, other) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let mut editor = Editor::open(view, DatabaseViewContent::CONTENT_TYPE);

    seed(&mut editor, view, database);
    editor.to_replica(view, DatabaseViewContent::CONTENT_TYPE, &FromEditor::Resend);
    be_host_stack::flush_and_send();
    be_host_stack::wait_until("the view references its database", |shared| {
        let node = shared.graph.get(view)?;
        (node.references.as_deref() == Some(&[database][..])).then_some(())
    });

    seed(&mut editor, view, other);
    be_host_stack::flush_and_send();
    // The seed wrote its references with no replica open: the editor's may still be opening.
    let held = be_host_stack::wait_until("the editor's replica shows the view", |shared| {
        shared.blocks.get(&view).cloned()
    });
    let shown = DatabaseViewContent::decode(held.bytes()).expect("a database view");
    assert_eq!(shown.root().database, Some(database.into()));
}
