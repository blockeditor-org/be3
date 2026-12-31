use super::*;
use be_block_model::{Bounds, ObjectId};
use be_sdk_beui::DropAction;
use be_sdk_beui::beui::clipboard::CanvasItems;
use be_type_infinite_canvas::Entity;

/// A layer without pixels has none to bring, so it is not taken out of the canvas its group left.
#[test]
fn a_member_that_cant_be_brought_along_stays_in_its_group() {
    let group = group();
    let mut slab = slab(1, CanvasPoint::new(-80.0, 0.0));
    slab.name_holder(group.id);
    let mut layer = raster_layer(2, CanvasPoint::new(80.0, 0.0), 8);
    layer.name_holder(group.id);
    let mut source = editor(&[group.clone(), slab.clone(), layer.clone()]);
    source.click("infinite-canvas.dock.tool.Cursor");
    let home = source.rect_of(&format!("infinite-canvas.entity.{}", slab.id));
    source.down(home.center(), PointerButton::Primary);
    source.hover(home.center() + Vec2::new(40.0, 0.0));
    source.hover(be_sdk_beui::beui::pos2(-20.0, home.center().y));
    let drags = source.take_drags();
    let [Some(start)] = &drags[..] else {
        panic!("it left the canvas once: {drags:?}");
    };
    let items = start.items.clone();
    let decoded = items.iter().find_map(|item| item.decode::<CanvasItems>());
    let from = decoded.unwrap().canvas;

    let mut target = editor(&[]);
    let whole = editor(&[group.clone(), slab.clone(), layer.clone()]);
    hold_canvas(&whole, &mut target, from);
    let cropped = Entity::PIXELS.reshape(ObjectId::from_uuid(layer.id), Bounds::new(0, 0, 0, 0));
    target.edit::<CanvasContent>(Some(from), &cropped.into());
    target.run();
    let at = target.rect_of("infinite-canvas.canvas").center();
    target.drag_items(at, items, true, DropAction::Move);
    target.run();

    let landed = entities(&target);
    assert!(
        landed
            .iter()
            .any(|held| held.shape == CanvasShape::Rectangle)
    );
    let left = Canvas::entities(&target.content::<CanvasContent>(Some(from)));
    let left: Vec<_> = left.iter().map(|held| (held.id, held.holder())).collect();
    assert_eq!(left, [(group.id, None), (layer.id, Some(group.id))]);
}
