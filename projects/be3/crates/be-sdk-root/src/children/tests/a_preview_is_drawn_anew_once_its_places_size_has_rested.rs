use super::*;

/// A zoom of its placer changes its place's size with every frame, for which its last picture is
/// stretched: it is drawn anew once the size stood, in one go.
#[test]
fn a_preview_is_drawn_anew_once_its_places_size_has_rested() {
    let ms = Duration::from_millis;
    let mut child = wanted(placed(rect((0.0, 0.0), (400.0, 200.0)), ChildMode::Preview));
    child.placed = true;
    let settle = |child: &mut Child, at: (f32, f32), size: (f32, f32), now: Duration| {
        child.placement.rect =
            Rect::from_min_size(pos2(at.0, at.1), be_lib_geometry::vec2(size.0, size.1));
        drawn_at::settled(child, now);
        let size = child
            .editor
            .drawn_at
            .borrow()
            .size()
            .expect("it is a preview");
        (size.points.x, size.points.y)
    };
    let small = (400.0, 200.0);
    assert_eq!(settle(&mut child, (0.0, 0.0), small, ms(0)), small);
    // A pan leaves its size, and has nothing to wait for.
    assert_eq!(settle(&mut child, (90.0, 7.0), small, ms(10)), small);
    assert_eq!(drawn_at::next(), None);

    assert_eq!(
        settle(&mut child, (0.0, 0.0), (500.0, 250.0), ms(20)),
        small
    );
    assert_eq!(
        settle(&mut child, (0.0, 0.0), (800.0, 400.0), ms(120)),
        small
    );
    let rests = ms(120) + drawn_at::RESTS;
    assert_eq!(drawn_at::next(), Some(rests));
    let before = crate::changes::changes();
    drawn_at::due(rests - ms(1));
    assert_eq!(crate::changes::changes(), before);
    drawn_at::due(rests);
    assert!(crate::changes::changes() > before, "a settle has it drawn");
    assert_eq!(drawn_at::next(), None);
    assert_eq!(
        settle(&mut child, (0.0, 0.0), (800.0, 400.0), rests),
        (800.0, 400.0)
    );

    // Back where it was before it rested, it is as it was drawn.
    assert_eq!(
        settle(&mut child, (0.0, 0.0), (900.0, 450.0), rests + ms(10)),
        (800.0, 400.0)
    );
    settle(&mut child, (0.0, 0.0), (800.0, 400.0), rests + ms(20));
    assert_eq!(drawn_at::next(), None);
    let thin = be_lib_geometry::vec2(300.0, 0.75);
    assert!(drawn_at::same_shape(thin, thin, 0.0), "however thin");

    // In another shape its picture would be out of shape: it is drawn at once.
    assert_eq!(
        settle(&mut child, (0.0, 0.0), (800.0, 300.0), rests + ms(30)),
        (800.0, 300.0)
    );

    // Placed no more and again, it is as one placed first.
    child.placed = false;
    drawn_at::settled(&child, rests + ms(40));
    child.placed = true;
    assert_eq!(settle(&mut child, (0.0, 0.0), small, rests + ms(50)), small);
}
