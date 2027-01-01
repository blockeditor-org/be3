use super::*;

#[test]
fn a_window_placed_on_the_second_display_opens_there_at_its_size() {
    let first = WindowSize {
        size: Vec2::new(800.0, 600.0),
        scale: 1.0,
    };
    let second = WindowSize {
        size: Vec2::new(640.0, 480.0),
        scale: 2.0,
    };
    let dummy = Dummy {
        window: first,
        screen: None,
        displays: side_by_side(&[first, second]),
        top_levels: false,
        epaper: false,
    };
    let seen = seen_on(dummy, |setup| {
        let displays = setup.get::<Displays>().expect("the displays");
        let second = &displays.displays()[1];
        (displays.placement(&second.id), second.size)
    });
    assert_eq!(
        seen,
        vec![
            Seen {
                window: WindowId::MAIN,
                size: Some((800, 600)),
                scale: Some(1.0),
                origin: None,
                surface: Some((800, 600)),
            },
            Seen {
                window: WindowId::from_raw(7),
                size: Some((1280, 960)),
                scale: Some(2.0),
                origin: Some(Pos2::new(800.0, 0.0)),
                surface: Some((1280, 960)),
            },
        ]
    );
}
