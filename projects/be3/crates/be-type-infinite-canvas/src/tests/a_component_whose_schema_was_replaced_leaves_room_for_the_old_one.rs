use be_block_content::{ChildChange, ObjectId, Root};

use super::*;
use crate::{CanvasComponent, CanvasContent, Component, Entity, InfiniteCanvasOperation};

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
    let id = |content: &CanvasContent| {
        let entity = ObjectId::from_uuid(Canvas::entities(content)[0].id);
        content.ids(entity, Entity::COMPONENTS)[0]
    };
    let (held, other) = (id(&content), Uuid::new_v4());
    let meanwhile = Component::VALUES.put(held, &other, Some(&DatabaseValue::Block(link).into()));
    content.apply(&edit);
    content.apply(&meanwhile.into());

    let [mut entity] = Canvas::entities(&content).try_into().expect("one entity");
    let schemas = |entity: &CanvasEntity| -> Vec<Uuid> {
        (entity.components.iter())
            .map(|component| component.schema_id)
            .collect()
    };
    assert_eq!(schemas(&entity), [new, link], "it stays where it was");
    let mut replaced = component(new, "first");
    replaced
        .values
        .insert(link, DatabaseValue::Block(new).into());
    replaced
        .values
        .insert(other, DatabaseValue::Block(link).into());
    assert_eq!(entity.components[0], replaced);

    entity.components.push(component(old, "again"));
    // Two people do, at once.
    let again = InfiniteCanvasOperation::Update {
        entities: vec![entity],
    };
    let edits = [(); 2].map(|()| Canvas::edit_in(&content, &again));
    for edit in edits {
        content.apply(&edit);
    }

    let [entity] = Canvas::entities(&content).try_into().expect("one entity");
    assert_eq!(schemas(&entity), [new, link, old]);
    assert_eq!(entity.components[2], component(old, "again"));
}
