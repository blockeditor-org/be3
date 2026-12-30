use super::an_entity_of_a_newer_version_is_a_box_that_says_so_and_can_only_be_deleted::{
    NewerEntity, NewerShape,
};
use super::*;
use be_block_model::ObjectId;

#[test]
fn a_kind_of_group_a_newer_version_has_is_a_box_around_what_it_holds() {
    let group = group();
    let mut shapes = [1, 2].map(|index| {
        let at = CanvasPoint::new(index as f32 * 160.0 - 240.0, 0.0);
        slab(index, at)
    });
    for shape in &mut shapes {
        shape.name_holder(group.id);
    }
    let [first, second] = shapes;
    let mut editor = editor(&[group.clone(), first.clone(), second]);
    let star = NewerEntity::SHAPE.set(ObjectId::from_uuid(group.id), &Some(NewerShape::Star));
    editor.edit::<CanvasContent>(None, &star.into());
    editor.run();
    let rect = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        editor.rect_of(&format!("infinite-canvas.entity.{id}"))
    };
    let before = rect(&editor, first.id);
    assert_eq!(rect(&editor, group.id).left(), before.left());

    let mut moved = entities(&editor)[1].clone();
    moved.shift(CanvasPoint::new(-50.0, 0.0));
    apply(
        &mut editor,
        InfiniteCanvasOperation::Update {
            entities: vec![moved],
        },
    );
    editor.run();
    assert_eq!(rect(&editor, first.id).left(), before.left() - 50.0);
    assert_eq!(rect(&editor, group.id).left(), before.left() - 50.0);
}
