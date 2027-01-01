use super::*;
use beui::reactive::*;
use beui::styled::*;

/// The root goes over its surfaces several times a frame. What moves is stepped once in each, while
/// what changes in between still has the document run again.
#[test]
fn an_animation_runs_one_frame_at_each_time_of_the_clock() {
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let steps = Rc::<Cell<usize>>::default();
    let counts = Rc::clone(&steps);
    let mut surface = BeuiSurface::new(
        &root,
        4,
        (200, 100),
        1.0,
        || {},
        move || {
            let animation = create_animation(
                move |_| {
                    counts.set(counts.get() + 1);
                    true
                },
                || {},
            );
            animation.start();
            view! {
                <Root clear_color=ColorRole::Background>
                    <Frame />
                </Root>
            }
        },
    )
    .expect("the surface shows");
    let mut frames = |millis| {
        root.set_clock(Duration::from_millis(millis), Duration::ZERO, 0);
        let before = steps.get();
        for _ in 0..3 {
            surface.frame();
        }
        assert!(!surface.wants_frame());
        steps.get() - before
    };
    frames(0);
    assert_eq!(frames(16), 1);
    assert_eq!(frames(32), 1);
}
