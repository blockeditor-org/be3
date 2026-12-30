use be_block_content::{ChildChange, Root};

use super::*;
use crate::{CanvasComponent, CanvasContent, InfiniteCanvasOperation};

#[test]
fn a_component_whose_schema_was_replaced_leaves_room_for_the_old_one() {
    let [old, new, field, link] = std::array::from_fn(|_| Uuid::new_v4());
    let component = |schema_id: Uuid, name: &str| CanvasComponent {
        schema_id,
        values: [(field, DatabaseValue::String(name.to_owned()).into())].into(),
        unread: Default::default(),
    };
    let mut entity = rectangle();
    let content = canvas_run(
        &CanvasContent::default(),
        InfiniteCanvasOperation::Add {
            entity: Box::new(entity.clone()),
            pixels: None,
        },
    );
    entity.components = vec![component(old, "first"), component(link, "last")];
    entity.components[0]
        .values
        .insert(link, DatabaseValue::Block(old).into());
    let mut content = canvas_run(
        &content,
        InfiniteCanvasOperation::Update {
            entities: vec![entity],
        },
    );

    let edit = Canvas::child_edit(&content, ChildChange::Replace { old, new }, 0)
        .expect("the canvas takes the replacement");
    content.apply(&edit);

    let [mut entity] = Canvas::entities(&content).try_into().expect("one entity");
    let schemas = |entity: &CanvasEntity| -> Vec<Uuid> {
        (entity.components.iter())
            .map(|component| component.schema_id)
            .collect()
    };
    assert_eq!(schemas(&entity), [new, link], "it stays where it was");
    let mut replaced = component(new, "first");
    replaced.values.insert(link, DatabaseValue::Block(new).into());
    assert_eq!(entity.components[0], replaced);

    entity.components.push(component(old, "again"));
    let content = canvas_run(
        &content,
        InfiniteCanvasOperation::Update {
            entities: vec![entity],
        },
    );

    let [entity] = Canvas::entities(&content).try_into().expect("one entity");
    assert_eq!(schemas(&entity), [new, link, old]);
    assert_eq!(entity.components[2], component(old, "again"));
}
