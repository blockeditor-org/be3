use super::*;
use be_block_content::{BlockContent, LiveEdit};
use be_block_model::{Anchor, BlockRef, Change, Document, Edit, List, Model, ObjectId};
use be_type_database::database::DatabaseRow;
use be_type_database::{Database, DatabaseContent};

/// `Database` as a newer build writes it, a row of which holds something more that must be
/// understood.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PinnedRows {
    rows: List<PinnedRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PinnedRow {
    page: Option<BlockRef>,
    #[schema(critical)]
    pinned: bool,
}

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
    transfers.queue_move(
        &mut host,
        crate::transfers::Change::own(),
        note,
        NOTE,
        source,
        to,
        false,
    );
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    wait_lists(from, &[]);

    let row = PinnedRow {
        page: None,
        pinned: true,
    };
    let pinned = Document::new(&PinnedRows {
        rows: List::with_ids([(row_id, row)]),
    });
    let pinned = DatabaseContent::from_bytes(&pinned.to_bytes()).expect("the rows decode");
    let removal = Edit::from(Change::remove(row_id));
    let back = pinned.step(&removal).expect("the row is there").undo();
    let pinned = Edit(removal.0.into_iter().chain(back.0).collect());
    be_host_stack::operate(from, DatabaseContent::encode_operation(&pinned));
    step_back(from, false, &mut transfers, &mut host);
    assert!(refused(
        "Note wasn't moved: a newer version of be-host changed Rows. Update this device, then try again."
    ));
    be_host_stack::flush();
    wait_lists(to, &[note]);
    assert_eq!(parent_now(note), Some(BlockParent::Block(to)));
}
