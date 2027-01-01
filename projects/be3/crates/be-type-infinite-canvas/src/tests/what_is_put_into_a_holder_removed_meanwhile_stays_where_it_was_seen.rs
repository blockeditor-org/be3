use super::*;

#[test]
fn what_is_put_into_a_holder_removed_meanwhile_stays_where_it_was_seen() {
    let transform =
        |x, y| CanvasTransform::new(CanvasPoint::new(x, y), CanvasPoint::new(100.0, 80.0), 0.0);
    let mut frame = CanvasEntity::new(CanvasShape::Frame, transform(0.0, 0.0));
    frame.center_at(CanvasPoint::new(300.0, 40.0));
    let base = CanvasContent::new(&Canvas::with_entities(vec![frame.clone()]));
    let mut made = CanvasEntity::new(CanvasShape::Rectangle, transform(310.0, 50.0));
    CanvasReader::new(&base).put_into(&mut made, frame.id);
    let add = Canvas::edit_in(
        &base,
        &InfiniteCanvasOperation::Add {
            entity: Box::new(made.clone()),
            pixels: None,
        },
    );
    let remove = InfiniteCanvasOperation::Remove {
        ids: vec![frame.id],
    };
    let remove = Canvas::edit_in(&base, &remove);

    let there = |content: &CanvasContent| {
        let made = CanvasReader::new(content).entity(made.id).expect("there");
        (made.holder(), made.transform())
    };
    let seen = transform(310.0, 50.0);
    let added = edited(&base, [add.clone()]);
    assert_eq!(there(&added), (Some(frame.id), seen));
    assert_eq!(
        CanvasReader::new(&added).entity(made.id),
        Some(made.clone())
    );
    assert_eq!(there(&edited(&base, [remove, add])), (None, seen));
}
