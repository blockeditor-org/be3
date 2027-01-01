use super::*;

#[test]
fn the_headless_platform_opens_top_level_windows_when_told() {
    let window = WindowSize::parse(HEADLESS_WINDOW_SIZE).unwrap();
    assert_eq!(
        choose(
            &["winit"],
            with(&[(PLATFORM, "headless"), (HEADLESS_TOP_LEVELS, "1")])
        ),
        Ok(Choice {
            platform: Base::Headless {
                window,
                screen: None,
                displays: Vec::new(),
                top_levels: true,
                epaper: false,
                pinned_clock: false,
            },
            ..NATIVE
        })
    );
}
