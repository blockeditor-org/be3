use super::*;
use be_block_content::{BlockContent, LiveEdit};
use be_block_model::{Anchor, BlockRef, ObjectId};
use be_type_database::database::DatabaseRow;
use be_type_database::{Database, DatabaseContent};

/// A database row changed since into what this build does not read takes no block back: the block
/// stays in the folder it went to, though the database has the step that says which row it was.
#[test]
fn undoing_a_move_out_of_what_is_locked_since_leaves_the_block_where_it_went() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let to = folder("To");
    let note = block_of(NOTE, "Note", BlockParent::Root);
    let row = DatabaseRow {
        page: Some(BlockRef(note)),
        ..DatabaseRow::default()
    };
    let (row_id, rows) = Database::ROWS.insert(ObjectId::ROOT, Anchor::End, &row);
    let mut content = DatabaseContent::default();
    content.apply(&rows.into());
    let from = made_of(
        DatabaseContent::CONTENT_TYPE,
        "Rows",
        BlockParent::Root,
        Some(content.written()),
    );
    be_host_stack::hold(from, DatabaseContent::CONTENT_TYPE);
    be_host_stack::set_parent(note, BlockParent::Block(from));
    wait_lists(from, &[note]);
    let source = SidebarDragSource::Block(from);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, to, false);
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    wait_lists(from, &[]);

    // The row's page, set to what is no block.
    let locking = be_block_model::Change::Set {
        object: row_id,
        field: 2,
        value: be_wasm_schema::encode(&7_u64)
            .expect("a number encodes")
            .into(),
    };
    let locking = DatabaseContent::encode_operation(&locking.into());
    be_host_stack::operate(from, locking);
    step_back(from, false, &mut transfers, &mut host);
    assert!(refused(
        "Note wasn't moved: a newer version of be-host changed Rows. Update this device, then try again."
    ));
    be_host_stack::flush();
    wait_lists(to, &[note]);
    assert_eq!(parent_now(note), Some(BlockParent::Block(to)));
}
