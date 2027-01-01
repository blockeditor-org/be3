use super::*;
use crate::{CanvasComponent, CanvasContent, InfiniteCanvasOperation};

#[test]
fn a_component_added_to_one_entity_on_both_sides_is_kept_once() {
    let (schema, name, size) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let original = rectangle();
    let base = canvas_run(
        &CanvasContent::default(),
        InfiniteCanvasOperation::Add {
            entity: Box::new(original.clone()),
            pixels: None,
        },
    );
    let with = |field: Uuid, value: DatabaseValue| {
        let mut entity = original.clone();
        entity.components = vec![CanvasComponent {
            schema_id: schema,
            values: [(field, value.into())].into_iter().collect(),
            unread: Default::default(),
        }];
        InfiniteCanvasOperation::Update {
            entities: vec![entity],
        }
    };
    let ours = canvas_run(&base, with(name, DatabaseValue::String("box".to_owned())));
    let theirs = canvas_run(&base, with(size, DatabaseValue::Number(3.0)));

    let (merged, _) = merged(&base, &ours, &theirs);

    let [entity] = Canvas::entities(&merged).try_into().expect("one entity");
    assert_eq!(entity.components.len(), 1);
    assert_eq!(entity.components[0].schema_id, schema);
    assert_eq!(entity.components[0].values.len(), 2);
}
