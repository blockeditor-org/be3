use super::*;

use be_block_graph::BlockParent;
use be_type_database::database_view::{DatabaseView, DatabaseViewContent};

/// An editor replaces the content of the block it shows, which then references what its content
/// names.
#[test]
fn a_database_view_given_content_references_its_database() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(DatabaseViewContent::CONTENT_TYPE);
    let (view, database) = (Uuid::new_v4(), Uuid::new_v4());
    be_host_stack::create(
        view,
        DatabaseViewContent::CONTENT_TYPE,
        BlockParent::Root,
        Default::default(),
        None,
        false,
    );
    be_host_stack::wait_until("the view is made", |shared| {
        shared.graph.get(view).map(|_| ())
    });
    let mut editor = Editor::open(view, DatabaseViewContent::CONTENT_TYPE);
    let written = editor.ask(|| {
        blocks::write_content(
            view.into_bytes(),
            DatabaseViewContent::CONTENT_TYPE.into_bytes(),
            DatabaseViewContent::new(&DatabaseView::of(database)).written(),
        )
    });
    assert_eq!(written.take(), Some(Ok(())));
    editor.to_replica(view, DatabaseViewContent::CONTENT_TYPE, &FromEditor::Resend);
    be_host_stack::flush_and_send();
    be_host_stack::wait_until("the view references its database", |shared| {
        let node = shared.graph.get(view)?;
        (node.references.as_deref() == Some(&[database][..])).then_some(())
    });
}
