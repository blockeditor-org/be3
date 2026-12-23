use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{PointerButton, PointerId, PointerInput, PointerStage};

/// Sets `over` while the mouse is over its content, or any pointer, a finger too, that came down
/// on it still presses: what is under a pointer must not move from it. It takes no press.
#[component]
pub fn PointerOver(over: Signal<bool>, #[prop(children)] children: Child) -> NodeId {
    let hovered = create_signal(false);
    let pressing = create_signal(Vec::<PointerId>::new());
    create_effect(move || {
        over.set(hovered.get() || pressing.with(|held| !held.is_empty()));
    });
    let hear = move |input: PointerInput| {
        // A middle press is the scroll's, which can take it without this hearing its end.
        if input.button == Some(PointerButton::Middle) {
            return false;
        }
        match input.stage {
            PointerStage::Down => pressing.update(|held| held.push(input.pointer)),
            PointerStage::Up | PointerStage::Cancel => {
                pressing.update(|held| held.retain(|pointer| *pointer != input.pointer));
            }
            PointerStage::Move | PointerStage::Held => {}
        }
        false
    };
    view! {
        <Interactive touch_target=false on_hover_change={hovered} on_pointer={hear}>
            {children}
        </Interactive>
    }
}
