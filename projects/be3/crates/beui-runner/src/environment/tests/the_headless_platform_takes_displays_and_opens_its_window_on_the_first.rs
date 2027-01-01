use super::*;

#[test]
fn the_headless_platform_takes_displays_and_opens_its_window_on_the_first() {
    let first = WindowSize {
        size: Vec2::new(800.0, 600.0),
        scale: 1.0,
    };
    let second = WindowSize {
        size: Vec2::new(640.0, 480.0),
        scale: 2.0,
    };
    assert_eq!(
        choose(
            &["winit"],
            with(&[
                (PLATFORM, "headless"),
                (HEADLESS_DISPLAYS, "800x600, 640x480@2")
            ])
        ),
        Ok(Choice {
            platform: Base::Headless {
                window: first,
                screen: None,
                displays: vec![first, second],
                top_levels: false,
                epaper: false,
                pinned_clock: false,
            },
            ..NATIVE
        })
    );
    assert_eq!(
        choose(
            &["winit"],
            with(&[(PLATFORM, "headless"), (HEADLESS_DISPLAYS, "800x600,wide")])
        ),
        Err(
            "BEUI_HEADLESS_DISPLAYS takes WIDTHxHEIGHT[@SCALE] for each display, not wide"
                .to_owned()
        )
    );
}
