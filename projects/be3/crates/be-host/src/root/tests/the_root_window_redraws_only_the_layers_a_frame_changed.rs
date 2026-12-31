use super::*;

#[test]
fn the_root_window_redraws_only_the_layers_a_frame_changed() {
    // The window: a large layer below, a small one above it, each with its last present.
    let drawn = vec![
        (layer(1, 0.0, 1000.0), presented(7, 6, None)),
        (layer(2, 100.0, 20.0), presented(3, 2, None)),
    ];

    let moved = vec![
        (layer(1, 0.0, 1000.0), presented(7, 6, None)),
        (layer(2, 130.0, 20.0), presented(3, 2, None)),
    ];
    let damage = changed_area(&drawn, &moved, EYE)
        .expect("the same order")
        .shown;
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(99.0, -1.0), pos2(151.0, 21.0)),
        "a small layer moving redraws where it was and is, with a point around for the pixels its edges touch, not the large layer under it"
    );

    let redrawn = vec![
        (layer(1, 0.0, 1000.0), presented(7, 6, None)),
        (layer(2, 100.0, 20.0), presented(4, 3, None)),
    ];
    let damage = changed_area(&drawn, &redrawn, EYE)
        .expect("the same order")
        .shown;
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(99.0, -1.0), pos2(121.0, 21.0))
    );

    // The large layer presented again, naming the caret it changed: only that part of it.
    let caret = Rect::from_min_max(pos2(300.0, 40.0), pos2(302.0, 56.0));
    let typed = vec![
        (layer(1, 0.0, 1000.0), presented(8, 7, Some(vec![caret]))),
        (layer(2, 100.0, 20.0), presented(3, 2, None)),
    ];
    let damage = changed_area(&drawn, &typed, EYE)
        .expect("the same order")
        .shown;
    assert_eq!(
        damage.bounds(),
        caret.expand(2.0),
        "a present that names what it changed redraws only that of its layer, a surface pixel and \
         a point around it"
    );
    // Shown three times its pixels (mid-zoom), the surface pixel around the caret is three
    // points wide in the window.
    let zoomed = |scale: f32, serials| {
        let mut zoomed = layer(1, 0.0, 1000.0);
        zoomed.transform.xx = scale;
        zoomed.transform.yy = scale;
        vec![(zoomed, serials)]
    };
    let damage = changed_area(
        &zoomed(3.0, presented(7, 6, None)),
        &zoomed(3.0, presented(8, 7, Some(vec![caret]))),
        EYE,
    )
    .expect("the same order")
    .shown;
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(896.0, 116.0), pos2(910.0, 172.0)),
        "the caret's ghost is redrawn where a zoomed surface pixel blends it"
    );
    // At a fractional scale its edges fall between the window's pixels, which the point around
    // it covers.
    let damage = changed_area(
        &zoomed(1.5, presented(7, 6, None)),
        &zoomed(1.5, presented(8, 7, Some(vec![caret]))),
        EYE,
    )
    .expect("the same order")
    .shown;
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(447.5, 57.5), pos2(455.5, 86.5)),
        "at 1.5 times, the caret's surface pixel and a point around it"
    );
    let skipped = vec![
        (layer(1, 0.0, 1000.0), presented(9, 8, Some(vec![caret]))),
        (layer(2, 100.0, 20.0), presented(3, 2, None)),
    ];
    let damage = changed_area(&drawn, &skipped, EYE)
        .expect("the same order")
        .shown;
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(-1.0, -1.0), pos2(1001.0, 1001.0)),
        "one whose present before was never drawn redraws its layer whole"
    );

    assert!(changed_area(&drawn, &drawn, EYE).is_some_and(|changed| changed.shown.is_empty()));
    for (was, is) in [(&drawn[..1], &drawn[..]), (&drawn[..], &drawn[..1])] {
        let damage = changed_area(was, is, EYE)
            .expect("the rest are in the same order")
            .shown;
        assert_eq!(
            damage.bounds(),
            Rect::from_min_max(pos2(99.0, -1.0), pos2(121.0, 21.0)),
            "one that comes or goes redraws where it is or was"
        );
    }

    let restacked = vec![drawn[1].clone(), drawn[0].clone()];
    assert_eq!(
        changed_area(&drawn, &restacked, EYE),
        None,
        "a new stack redraws everything"
    );
}
