use std::collections::BTreeMap;

use crate::{
    Canvas, CanvasComponent, CanvasContent, CanvasEntity, CanvasPoint, CanvasShape,
    CanvasTransform, InfiniteCanvasOperation,
};
use be_block_content::{ChildChange, Root};
use be_type_database::database::{CellValue, DatabaseValue, RowRef};
use uuid::Uuid;

fn entity(shape: CanvasShape, components: Vec<CanvasComponent>) -> CanvasEntity {
    CanvasEntity {
        components,
        ..CanvasEntity::new(
            shape,
            CanvasTransform::new(CanvasPoint::default(), CanvasPoint::new(1.0, 1.0), 0.0),
        )
    }
}

fn component(schema: Uuid, values: &[(Uuid, CellValue)]) -> CanvasComponent {
    CanvasComponent {
        schema_id: schema,
        values: values.iter().cloned().collect::<BTreeMap<_, _>>(),
        unread: Default::default(),
    }
}

fn child(content: &mut CanvasContent, change: ChildChange) {
    let edit = Canvas::child_edit(content, change, 0).unwrap();
    content.apply(&edit);
}

#[test]
fn canvas_children_are_removed_repointed_or_merged() {
    let [shown, old, new, linked] = std::array::from_fn(|_| Uuid::new_v4());
    let [kept, moved, related, row] = std::array::from_fn(|_| Uuid::new_v4());
    let link = |database| CellValue::Links(vec![RowRef { database, row }]);
    let tagged = entity(
        CanvasShape::Rectangle,
        vec![
            component(
                old,
                &[
                    (kept, DatabaseValue::String("old".into()).into()),
                    (moved, DatabaseValue::String("moved".into()).into()),
                    (related, link(shown)),
                ],
            ),
            component(new, &[(kept, DatabaseValue::String("new".into()).into())]),
            component(
                linked,
                &[
                    (kept, DatabaseValue::Block(shown).into()),
                    (related, link(old)),
                ],
            ),
        ],
    );
    let mut content = CanvasContent::default();
    for entity in [
        CanvasEntity {
            block: Some(shown),
            ..entity(CanvasShape::Editor, Vec::new())
        },
        tagged,
    ] {
        let edit = crate::Canvas::edit_in(
            &content,
            &InfiniteCanvasOperation::Add {
                entity: Box::new(entity),
                pixels: None,
            },
        );
        content.apply(&edit);
    }
    assert_eq!(
        be_block_content::BlockContent::references(&content),
        [shown, old, new, linked]
    );

    child(&mut content, ChildChange::Replace { old, new });
    let entities = content.root().entities();
    let components = &entities[1].components;
    assert_eq!(components.len(), 2);
    let merged = &components[0];
    assert_eq!(merged.schema_id, new);
    assert_eq!(
        merged.values,
        BTreeMap::from([
            (kept, DatabaseValue::String("new".into()).into()),
            (moved, DatabaseValue::String("moved".into()).into()),
            (related, link(shown)),
        ])
    );
    assert_eq!(components[1].values[&related], link(new));

    child(&mut content, ChildChange::Delete(shown));
    let entities = content.root().entities();
    assert_eq!(entities.len(), 1);
    let [merged, other] = &entities[0].components[..] else {
        panic!("both stay");
    };
    assert_eq!(merged.values.len(), 2);
    assert_eq!(other.values, BTreeMap::from([(related, link(new))]));
}
