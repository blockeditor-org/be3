use super::*;

use be_block_graph::{Access, BlockParent};
use be_sdk_api::BlockQuery;
use be_type_database::database_view::{DatabaseView, DatabaseViewContent};
use be_type_example_counter::CounterContent;

fn cut(editor: &mut Editor, blocks: &[Uuid], holder: Uuid) {
    let cut = editor.ask(|| services::cut_blocks(blocks.to_vec(), holder));
    assert_eq!(cut.take(), Some(Ok(())));
}

/// Pastes `block` into `folder`, answering where its cut was from.
fn paste(editor: &mut Editor, block: Uuid, folder: Uuid) -> Option<Uuid> {
    paste_by(editor, block, folder, false)
}

/// Pastes as `paste`, by an editor that `moves` what was cut itself.
fn paste_by(editor: &mut Editor, block: Uuid, folder: Uuid, moves: bool) -> Option<Uuid> {
    let [pasted]: [_; 1] = editor
        .paste(&[block], folder, moves)
        .try_into()
        .expect("the block is answered");
    assert_eq!(pasted.moved, moves, "only a cut block itself is moved");
    pasted.cut_from
}

/// The first paste after a reference was cut names the block it was cut from, while that block
/// holds it and is not deleted; any other paste links.
#[test]
fn a_paste_names_where_a_cut_reference_was_cut_from_once() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(DatabaseViewContent::CONTENT_TYPE);
    knows(CounterContent::CONTENT_TYPE);
    let (holder, linked, folder) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    for (block, content_type) in [
        (holder, DatabaseViewContent::CONTENT_TYPE),
        (linked, CounterContent::CONTENT_TYPE),
        (folder, CounterContent::CONTENT_TYPE),
    ] {
        be_host_stack::create(
            block,
            content_type,
            BlockParent::Root,
            Default::default(),
            None,
            false,
        );
    }
    be_host_stack::wait_until("the view is made", |shared| {
        shared.graph.get(holder).map(|_| ())
    });
    let mut editor = Editor::open(holder, DatabaseViewContent::CONTENT_TYPE);
    // It shows what it cuts, so the stack keeps it.
    editor.watch(BlockSubject::Blocks(BlockQuery::Block(linked)));
    let written = editor.ask(|| {
        blocks::write_content(
            holder,
            DatabaseViewContent::CONTENT_TYPE,
            DatabaseViewContent::new(&DatabaseView::of(linked)).written(),
        )
    });
    assert_eq!(written.take(), Some(Ok(())));
    editor.to_replica(
        holder,
        DatabaseViewContent::CONTENT_TYPE,
        &FromEditor::Resend,
    );
    be_host_stack::flush_and_send();
    be_host_stack::wait_until("the holder references the linked block", |shared| {
        let node = shared.graph.get(holder)?;
        (node.references.as_deref() == Some(&[linked][..])).then_some(())
    });

    assert_eq!(paste(&mut editor, linked, folder), None, "nothing was cut");

    cut(&mut editor, &[linked], holder);
    assert_eq!(
        paste(&mut editor, linked, folder),
        Some(holder),
        "the first paste after the cut names the block the reference was cut from"
    );
    assert_eq!(
        paste(&mut editor, linked, folder),
        None,
        "that paste used the cut up, so the next one links"
    );

    cut(&mut editor, &[linked], folder);
    assert_eq!(
        paste(&mut editor, linked, folder),
        None,
        "a block that does not hold the reference is not named"
    );

    cut(&mut editor, &[linked], holder);
    cut(&mut editor, &[], Uuid::nil());
    assert_eq!(
        paste(&mut editor, linked, folder),
        None,
        "a copy after the cut forgets it, so the paste links"
    );

    // What the account may not change neither takes what was cut nor lets it be cut there.
    let may_only_view = |block| be_host_stack::simulate_access(block, Some(Access::View));
    cut(&mut editor, &[linked], holder);
    may_only_view(folder);
    assert_eq!(paste(&mut editor, linked, folder), None);
    be_host_stack::forget_simulated_access();
    assert_eq!(
        paste(&mut editor, linked, folder),
        Some(holder),
        "a paste that was refused left it cut"
    );
    cut(&mut editor, &[linked], holder);
    may_only_view(holder);
    cut(&mut editor, &[linked], holder);
    be_host_stack::forget_simulated_access();
    assert_eq!(
        paste(&mut editor, linked, folder),
        None,
        "a cut that was refused is still the last, so the one before it is over"
    );

    be_host_stack::set_parent(linked, BlockParent::Block(holder));
    cut(&mut editor, &[linked], holder);
    assert_eq!(
        paste_by(&mut editor, linked, folder, true),
        Some(holder),
        "an editor that moves what was cut itself is told the parent"
    );
    let parent = be_host_stack::node(linked).and_then(|node| node.parent);
    assert_eq!(parent, Some(BlockParent::Block(holder)), "nothing moved it");
    be_host_stack::set_parent(linked, BlockParent::Root);

    cut(&mut editor, &[linked], holder);
    be_host_stack::set_parent(holder, BlockParent::Detached);
    assert_eq!(
        paste(&mut editor, linked, folder),
        None,
        "nor is a deleted one named"
    );
}
