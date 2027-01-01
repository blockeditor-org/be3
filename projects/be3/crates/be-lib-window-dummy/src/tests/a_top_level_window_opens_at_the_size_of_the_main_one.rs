use super::*;

/// As on a phone, where each fills the screen whatever size it asks for.
#[test]
fn a_top_level_window_opens_at_the_size_of_the_main_one() {
    let dummy = Dummy {
        window: WindowSize {
            size: Vec2::new(400.0, 800.0),
            scale: 2.0,
        },
        screen: None,
        displays: Vec::new(),
        top_levels: true,
        epaper: false,
    };
    let seen = seen_on(dummy, |setup| {
        setup
            .get::<TopLevels>()
            .expect("it opens top-level windows");
        (TopLevels::placement(), Vec2::new(10.0, 10.0))
    });
    let shown = |window| Seen {
        window,
        size: Some((800, 1600)),
        scale: Some(2.0),
        origin: None,
        surface: Some((800, 1600)),
    };
    assert_eq!(seen, [shown(WindowId::MAIN), shown(WindowId::from_raw(7))]);
}
