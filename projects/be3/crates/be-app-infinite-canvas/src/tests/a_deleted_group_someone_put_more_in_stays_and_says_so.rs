use super::*;

/// The deletion of a group takes what the person saw in it: with more put in meanwhile, it is
/// refused, and they are told once.
#[test]
fn a_deleted_group_someone_put_more_in_stays_and_says_so() {
    let mut group = group();
    group.id = Uuid::from_u128(9);
    let mut held = slab(1, CanvasPoint::default());
    held.name_holder(group.id);
    let added = slab(2, CanvasPoint::new(0.0, 160.0));
    let mut editor = vector_editor(&[group.clone(), held.clone(), added.clone()]);
    let base = editor.content::<CanvasContent>(None);

    let shown = editor.rect_of(&format!("infinite-canvas.entity.{}", held.id));
    editor.click(shown.center());
    editor.click("infinite-canvas.selection-bar.delete");
    assert_eq!(entities(&editor).len(), 1);
    assert_eq!(editor.take_reported_failures(), Vec::<String>::new());

    let ids = vec![group.id];
    let deleted = Canvas::edit_in(&base, &InfiniteCanvasOperation::Remove { ids });
    let put = InfiniteCanvasOperation::Place {
        ids: vec![added.id],
        holder: Some(group.id),
        below: None,
    };
    let mut both = base.clone();
    both.apply(&Canvas::edit_in(&base, &put));
    both.apply(&deleted);
    editor.hold(None, both.clone());
    editor.run();
    assert_eq!(entities(&editor).len(), 3);
    assert_eq!(
        editor.take_reported_failures(),
        ["What you deleted stays: someone put something in it meanwhile."]
    );
    editor.hold(None, both);
    editor.run();
    assert_eq!(editor.take_reported_failures(), Vec::<String>::new());
}
