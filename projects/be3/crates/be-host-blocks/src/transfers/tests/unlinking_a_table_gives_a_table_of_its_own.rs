use super::*;

use be_block_content::block_url::block_url;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue, Made};
use be_type_database::database_schema::{DatabaseFieldType, HoldsFields};
use be_type_database::database_view::DatabaseView;
use be_type_text::{TextBlock, TextContent};

/// What `block` holds, once it is open.
fn read<C: BlockContent>(block: Uuid) -> C {
    be_host_stack::hold(block, C::CONTENT_TYPE);
    be_host_stack::wait_until("it is open", |_| {
        C::decode(be_host_stack::content(block)?.bytes()).ok()
    })
}

/// A note names a table: unlinked, it names a table of its own, with the fields, the rows and the
/// view the first has. So with the server gone too.
#[test]
fn unlinking_a_table_gives_a_table_of_its_own() {
    let mut harness = be_host_testing::Harness::start();
    harness.connect();
    let _app = says_of_children(NOTE, r#"{"replace": true}"#);
    let organization = be_host_stack::running_organization().expect("the stack runs");
    let table = Uuid::now_v7();
    let (field, column) = Database::add_field("Name", DatabaseFieldType::String);
    let named = DatabaseValue::String("Tent".into());
    let made = Made::new(std::time::Duration::from_secs(1), Some(Uuid::now_v7()));
    let (_, added) = Database::add_row(made, [(field, named)]);
    let grouped = DatabaseView::set_group_by(Database::VIEW_ID, Some(field.into()));
    let mut held = DatabaseContent::default();
    for edit in [column, added, grouped] {
        held.apply(&edit);
    }
    be_host_stack::create(
        table,
        DatabaseContent::CONTENT_TYPE,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Packing"),
        Some(be_lib_parts::WrittenContent::whole(held.to_bytes())),
        false,
    );
    let link = TextBlock::of(&block_url("", organization, table));
    let notes = [(); 2].map(|()| made_of(NOTE, "Note", BlockParent::Root, Some(link.written())));
    for note in notes {
        be_host_stack::hold(note, NOTE);
    }
    be_host_stack::flush();
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    for (note, offline) in notes.into_iter().zip([false, true]) {
        if offline {
            harness.stop_server();
            be_host_stack::wait_until("the server is gone", |held| (!held.connected).then_some(()));
        }
        host.remember_type(note, NOTE);
        transfers.queue_copy(&mut host, table, note);
        step_until(&mut transfers, &mut host, "unlinked it", str::is_empty);

        let text = TextBlock::text(&read::<TextContent>(note));
        let copy = text.rsplit('/').next().and_then(|id| id.parse().ok());
        let copy: Uuid = copy.expect("the note names a block");
        assert_ne!(copy, table);
        be_host_stack::want(
            be_host_stack::Owner::Host,
            vec![be_host_stack::Query::Block(copy)],
        );
        be_host_stack::wait_until("the copy lies in the note", |_| {
            (parent_now(copy) == Some(BlockParent::Block(note))).then_some(())
        });
        assert_eq!(read::<DatabaseContent>(copy).root(), held.root());
    }
}
