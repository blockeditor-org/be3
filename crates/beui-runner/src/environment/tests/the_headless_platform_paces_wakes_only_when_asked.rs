use super::*;

fn headless(vsync: bool) -> Result<Choice, String> {
    Ok(Choice {
        platform: Base::Headless {
            window: WindowSize::parse(HEADLESS_WINDOW_SIZE).unwrap(),
            screen: None,
            pinned_clock: false,
            vsync,
        },
        ..NATIVE
    })
}

#[test]
fn the_headless_platform_paces_wakes_only_when_asked() {
    assert_eq!(
        choose(&["winit"], with(&[(PLATFORM, "headless")])),
        headless(false)
    );
    assert_eq!(
        choose(
            &["winit"],
            with(&[(PLATFORM, "headless"), (HEADLESS_VSYNC, "on")])
        ),
        headless(true)
    );
    assert_eq!(
        choose(
            &["winit"],
            with(&[(PLATFORM, "headless"), (HEADLESS_VSYNC, "60")])
        ),
        Err("BEUI_HEADLESS_VSYNC takes on or off, not 60".to_owned())
    );
    assert_eq!(
        choose(&["winit"], with(&[(HEADLESS_VSYNC, "on")])),
        Err("BEUI_HEADLESS_VSYNC is for the headless platform only".to_owned())
    );
}
