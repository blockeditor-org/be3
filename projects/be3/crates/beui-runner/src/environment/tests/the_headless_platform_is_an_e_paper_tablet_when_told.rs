use super::*;

#[test]
fn the_headless_platform_is_an_e_paper_tablet_when_told() {
    let window = WindowSize::parse(HEADLESS_WINDOW_SIZE).unwrap();
    assert_eq!(
        choose(
            &["winit"],
            with(&[(PLATFORM, "headless"), (HEADLESS_EPAPER, "1")])
        ),
        Ok(Choice {
            platform: Base::Headless {
                window,
                screen: None,
                displays: Vec::new(),
                top_levels: false,
                epaper: true,
                pinned_clock: false,
            },
            ..NATIVE
        })
    );
    assert_eq!(
        choose(
            &["winit"],
            with(&[(PLATFORM, "headless"), (HEADLESS_EPAPER, "yes")])
        ),
        Err("BEUI_HEADLESS_EPAPER takes 1, not yes".to_owned())
    );
    assert_eq!(
        choose(&["winit"], with(&[(HEADLESS_EPAPER, "1")])),
        Err("BEUI_HEADLESS_EPAPER is for the headless platform only".to_owned())
    );
}
