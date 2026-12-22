use be_lib_motion::Spring;
use be_lib_motion::rubber_band::{bounce, rubber_band};
use beui_components_unstyled::{OverscrollHandle, ScrollOverscroll};
use beui_view::primitives::Frame;
use beui_view::reactive::*;

/// A scroll let go past its end springs back near critically damped, at the speed it had.
const SPRING: Spring = Spring {
    stiffness: 180.0,
    damping: 26.832_815,
};

/// How far a scroll pulled past an end draws what it holds past it: the pull on a rubber band,
/// which gives less the further it goes, brought back on a spring once let go.
pub(crate) fn band(overscroll: OverscrollHandle) -> Memo<f32> {
    let OverscrollHandle {
        pull,
        let_go,
        bring_back,
        viewport,
        ..
    } = overscroll;
    let speed = StoredCell::new(0.0_f32);
    let back = create_animation(
        move |frame| {
            let (mut at, mut velocity) = (pull.get_untracked(), speed.get());
            bounce(&mut at, &mut velocity, frame.delta.as_secs_f32(), SPRING);
            speed.set(velocity);
            bring_back.call(at);
            at != 0.0
        },
        move || bring_back.call(0.0),
    );
    create_effect(move || match let_go.get() {
        Some(at) => {
            speed.set(at);
            back.start();
        }
        None => back.stop(),
    });
    create_memo(move || rubber_band(pull.get(), viewport.get()))
}

/// What a scroll holds, moved past the end it is pulled past.
#[component]
pub(crate) fn RubberBand(children: Child) -> NodeId {
    view! {
        <ScrollOverscroll>|overscroll: OverscrollHandle| {
            if !overscroll.pulls {
                return children;
            }
            let (band, direction) = (band(overscroll), overscroll.direction);
            view! {
                <Frame translate={move || direction.get().axes(-band.get(), 0.0)}>{children}</Frame>
            }
        }</ScrollOverscroll>
    }
}
