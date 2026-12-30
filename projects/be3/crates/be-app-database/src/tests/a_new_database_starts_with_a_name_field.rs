use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::{GraphCommand, at_once, creation};
use be_sdk_beui::{BeuiRoot, BlockParent};
use be_type_database::database_schema::DatabaseSchemaContent;

#[test]
fn a_new_database_starts_with_a_name_field() {
    let host = Host::default();
    let (creation, _open) = creation(&host, Creation::MAIN);

    let id = at_once(DatabaseRoot::create_block(creation)).unwrap();

    let commands = host.take_graph_commands();
    let seeded_as = |block: Uuid| {
        commands
            .iter()
            .find_map(|command| match command {
                GraphCommand::Create {
                    id,
                    content: Some(content),
                    ..
                } if *id == block => Some(content.bytes.clone()),
                _ => None,
            })
            .expect("the block was given content")
    };
    let database = DatabaseContent::decode(&seeded_as(id)).unwrap();
    let schema_id = database.root().schema.unwrap().into();
    let schema = DatabaseSchemaContent::decode(&seeded_as(schema_id)).unwrap();
    let fields = schema.root().fields();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].name, "Name");

    assert_eq!(database.references(), [schema_id]);
    assert!(commands.contains(&GraphCommand::SetParent {
        id: schema_id,
        parent: BlockParent::Block(id),
    }));
}
