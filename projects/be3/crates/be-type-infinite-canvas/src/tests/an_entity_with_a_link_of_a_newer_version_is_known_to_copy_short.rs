use std::collections::BTreeMap;

use be_block_model::{BlockRef, Document, List, Map, Misread, Model};
use be_type_database::database::{RowLink, RowRef};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedCanvas {
    entities: List<TimedEntity>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedEntity {
    shape: Option<CanvasShape>,
    components: List<TimedComponent>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedComponent {
    schema: Option<BlockRef>,
    links: Map<RowLink, TimedLink>,
}

/// As `Linked`, with two more, one of which no build may pass over that does not know it.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct TimedLink {
    #[schema(critical)]
    until: Option<u32>,
    note: String,
}

#[test]
fn an_entity_with_a_link_of_a_newer_version_is_known_to_copy_short() {
    let [schema, parent, blocks] = [1, 2, 3].map(Uuid::from_u128);
    let link = |field| RowLink {
        field,
        target: RowRef::default(),
    };
    let component = TimedComponent {
        schema: Some(BlockRef(schema)),
        links: [
            (
                link(parent),
                TimedLink {
                    until: Some(3),
                    ..TimedLink::default()
                },
            ),
            (
                link(blocks),
                TimedLink {
                    note: "since May".into(),
                    ..TimedLink::default()
                },
            ),
        ]
        .into_iter()
        .collect(),
    };
    let entity = TimedEntity {
        shape: Some(CanvasShape::Ellipse),
        components: [component].into_iter().collect(),
    };
    let newer = Document::new(&TimedCanvas {
        entities: [entity].into_iter().collect(),
    });
    let canvas = CanvasContent::from_bytes(&newer.to_bytes()).expect("the canvas reads");
    let entity = &Canvas::entities(&canvas)[0];
    let newer = [parent, blocks].map(|field| (field, Misread::Newer));
    assert_eq!(entity.components[0].unread, BTreeMap::from(newer));
    assert!(entity.copies_short());
}
