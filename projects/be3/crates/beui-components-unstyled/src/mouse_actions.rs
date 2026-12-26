use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::ScrollGesture;

/// What a mouse does over its content besides pressing it: a middle click, and the wheel.
#[component]
pub fn MouseActions(
    on_middle_click: Callback<()>,
    on_scroll: Callback<ScrollGesture>,
    #[prop(children)] children: Child,
) -> NodeId {
    let press = crate::Press::new().on_middle_click(on_middle_click);
    view! {
        <Interactive
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_wheel={crate::gestures::scroll_wheel(None, on_scroll)}
        >
            {children}
        </Interactive>
    }
}
