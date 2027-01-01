use super::*;
use crate::reactive::*;
use crate::styled::Slider;
use crate::{HostPlacement, LayerSpace, WindowId, WindowPlacement};

/// A bar in a window of its own over the foot of a page with a slider: the thumb follows the
/// pointer over the bar, whose points are told of in the bar's window.
#[test]
fn a_slider_dragged_over_another_window_goes_on_following_the_pointer() {
    let _root = RootScope::new();
    let (page, bar) = (WindowId::next(), WindowId::next());
    let slider = NodeRef::new();
    let held = Rc::new(RefCell::new(None));
    let document = build_node({
        let held = held.clone();
        move || {
            let value = create_signal(0.0_f32);
            *held.borrow_mut() = Some(value);
            let placed = |name: &str| WindowPlacement::Host(HostPlacement(name.to_owned()));
            view! {
                <Layers>
                    <Window
                        id={Some(page)}
                        size={vec2(200.0, 400.0)}
                        placement={placed("page")}
                    >|_handle: WindowHandle|
                        <Slider @node_ref=&slider value label="Volume" />
                    </Window>
                    <Window
                        id={Some(bar)}
                        size={vec2(200.0, 40.0)}
                        placement={placed("bar")}
                    >|_handle: WindowHandle|
                        <Frame />
                    </Window>
                </Layers>
            }
        }
    });
    let slider = slider.get();
    let value = held.borrow().expect("the signal is captured");
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    for (window, origin) in [(page, pos2(100.0, 50.0)), (bar, pos2(100.0, 250.0))] {
        let space = LayerSpace {
            to_host: crate::HostTransform {
                origin,
                scale: Vec2::splat(1.0),
            },
            ..LAYER_SPACE
        };
        (harness.context().windows()).set_layer_space(window, Some(space));
    }
    harness.frame(Vec::new());

    let rect = harness.document().node_rect(slider).expect("it is shown");
    let at = |along: f32| pos2(rect.min.x + rect.width() * along, rect.center().y);
    let button = |pos, pressed| Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
    };
    harness.frame_in(page, vec![button(at(0.25), true)]);
    harness.frame_in(page, vec![Input::PointerMoved(at(0.5))]);
    let half = value.get_untracked();
    assert!((half - 0.5).abs() < 0.05, "{half}");
    harness.frame_in(bar, vec![Input::PointerMoved(pos2(at(0.75).x, 20.0))]);
    let further = value.get_untracked();
    assert!((further - 0.75).abs() < 0.05, "over the bar: {further}");
    harness.frame_in(bar, vec![button(pos2(at(0.75).x, 20.0), false)]);
    assert_eq!(value.get_untracked(), further, "and is let go of there");
}
