use super::*;
use be_lib_ui_types::Modifiers;
use be_lib_ui_types::input::{BackEdge, BackGesture, Input};
use beui::reactive::*;
use beui::styled::*;

/// Two samples of a gesture that come with one frame are as far apart as they happened, which a
/// swipe's speed is read by.
#[test]
fn input_reaches_a_document_at_the_time_it_happened() {
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let heard = Rc::<RefCell<Vec<Instant>>>::default();
    let hears = Rc::clone(&heard);
    let mut surface = BeuiSurface::new(
        &root,
        4,
        (200, 100),
        1.0,
        || {},
        move || {
            on_back(true, move |_| hears.borrow_mut().push(input_time()));
            view! {
                <Root clear_color=ColorRole::Background>
                    <Frame />
                </Root>
            }
        },
    )
    .expect("the surface shows");
    surface.frame();

    root.set_clock(Duration::from_millis(100), Duration::ZERO, 0);
    let back = |gesture, millis: u64| Delivery {
        target: LayerId(4),
        surface: Surface::Root(4),
        input: Input::Back(gesture),
        time: Some(millis * 1_000_000),
        modifiers: Modifiers::NONE,
        over: None,
    };
    surface.input(&[
        back(
            BackGesture::Started {
                edge: BackEdge::Left,
            },
            20,
        ),
        back(BackGesture::Progressed(0.5), 70),
    ]);
    surface.frame();
    let heard = heard.borrow();
    let [first, second] = heard[..] else {
        panic!("both are heard: {heard:?}");
    };
    assert_eq!(second - first, Duration::from_millis(50));
}
