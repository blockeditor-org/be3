use super::*;

use be_block_content::block_url::block_url;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue, Made};
use be_type_database::database_schema::{DatabaseFieldType, DatabaseSchema, DatabaseSchemaContent};
use be_type_database::database_view::{DatabaseView, DatabaseViewContent};
use be_type_text::{TextBlock, TextContent};

/// The one block of `block_type` in `parent`, once it is listed.
fn within(parent: Uuid, block_type: Uuid) -> Uuid {
    let inside = be_host_stack::Query::Children(parent);
    be_host_stack::want(be_host_stack::Owner::Host, vec![inside.clone()]);
    be_host_stack::wait_until("the copy lists what is in it", |_| {
        let children = be_host_stack::query(inside.clone());
        let held = children.iter().find(|node| node.content_type == block_type);
        held.map(|node| node.id)
    })
}

/// What `block` holds, once it is open.
fn read<C: BlockContent>(block: Uuid) -> C {
    be_host_stack::hold(block, C::CONTENT_TYPE);
    be_host_stack::wait_until("it is open", |_| {
        C::decode(be_host_stack::content(block)?.bytes()).ok()
    })
}

/// A note names the view that holds a database: unlinked, it names a view of a database of its
/// own, with the schema and the rows the first has. So with the server gone too.
#[test]
fn unlinking_a_databases_view_gives_a_database_of_its_own() {
    let mut harness = be_host_testing::Harness::start();
    harness.connect();
    let _app = says_of_children(NOTE, r#"{"replace": true}"#);
    let organization = be_host_stack::running_organization().expect("the stack runs");
    let kinds = [
        DatabaseViewContent::CONTENT_TYPE,
        DatabaseContent::CONTENT_TYPE,
        DatabaseSchemaContent::CONTENT_TYPE,
    ];
    let [view, database, schema] = [(); 3].map(|()| Uuid::now_v7());
    let (field, column) = DatabaseSchema::add_field("Name", DatabaseFieldType::String);
    let named = DatabaseValue::String("Tent".into());
    let made = Made::new(std::time::Duration::from_secs(1), Some(Uuid::now_v7()));
    let (row, added) = Database::add_row(made.clone(), [(field, named.clone())]);
    let mut columns = DatabaseSchemaContent::new(&DatabaseSchema::default());
    columns.apply(&column);
    let mut rows = DatabaseContent::new(&Database::with_schema(schema));
    rows.apply(&added);
    let shown = DatabaseViewContent::new(&DatabaseView::of(database));
    let blocks = [
        (view, BlockParent::Root, shown.to_bytes()),
        (database, BlockParent::Block(view), rows.to_bytes()),
        (schema, BlockParent::Block(database), columns.to_bytes()),
    ];
    for ((block, parent, bytes), kind) in blocks.into_iter().zip(kinds) {
        be_host_stack::create(
            block,
            kind,
            parent,
            be_block_content::BlockMetadata::named("Packing"),
            Some(be_lib_parts::WrittenContent::whole(bytes)),
            false,
        );
    }
    let link = TextBlock::of(&block_url("", organization, view));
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
        transfers.queue_copy(&mut host, view, note);
        step_until(&mut transfers, &mut host, "unlinked it", str::is_empty);

        let text = TextBlock::text(&read::<TextContent>(note));
        let copy = text.rsplit('/').next().and_then(|id| id.parse().ok());
        let copy: Uuid = copy.expect("the note names a block");
        let copied = [copy, within(copy, kinds[1])];
        let copied = [copied[0], copied[1], within(copied[1], kinds[2])];
        assert!(
            [view, database, schema]
                .iter()
                .all(|old| !copied.contains(old))
        );
        be_host_stack::want(
            be_host_stack::Owner::Host,
            vec![be_host_stack::Query::Block(copy)],
        );
        be_host_stack::wait_until("the copy lies in the note", |_| {
            (parent_now(copy) == Some(BlockParent::Block(note))).then_some(())
        });
        let of = read::<DatabaseViewContent>(copy).root().database;
        assert_eq!(of.map(Uuid::from), Some(copied[1]));
        let rows = read::<DatabaseContent>(copied[1]);
        let rows = rows.root();
        assert_eq!(rows.schema.map(Uuid::from), Some(copied[2]));
        let held = rows.rows.iter().next().expect("its row came along");
        assert_eq!(held.id, row);
        assert_eq!(held.made.as_ref(), Some(&made));
        assert_eq!(held.value(field), Some(&named));
        assert!(
            read::<DatabaseSchemaContent>(copied[2])
                .root()
                .field_named("Name")
                .is_some()
        );
    }
}
