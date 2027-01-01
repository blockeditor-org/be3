use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::testing::{GraphCommand, Host, at_once, creation};
use be_sdk_beui::{BeuiRoot, Creation};
use be_type_database::database::DatabaseContent;

use crate::root::DatabaseRoot;

#[test]
fn a_new_database_starts_with_a_name_field() {
    let host = Host::default();
    let (creation, _open) = creation(&host, Creation::MAIN);

    let made = at_once(DatabaseRoot::create_block(creation)).unwrap();

    let commands = host.take_graph_commands();
    let created: Vec<_> = commands
        .iter()
        .filter_map(|command| match command {
            GraphCommand::Create { id, content, .. } => Some((*id, content.as_ref()?)),
            _ => None,
        })
        .collect();
    let [(id, content)] = created.as_slice() else {
        panic!("a table is one block: {commands:?}");
    };
    assert_eq!(*id, made);
    let fields = DatabaseContent::decode(&content.bytes)
        .unwrap()
        .root()
        .fields();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Name");
}
