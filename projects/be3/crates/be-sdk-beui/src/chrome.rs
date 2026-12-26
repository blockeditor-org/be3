use beui::reactive::*;
pub use beui::styled::theme::NARROW_WIDTH;
use beui::styled::{Container, narrower_than};
use beui::{NodeId, Vec2};

pub use beui::dock::SIDE_PANEL_WIDTH;

#[derive(Clone, Copy)]
struct ChromeLayout {
    narrow: Memo<bool>,
}

pub fn narrow_chrome() -> Memo<bool> {
    match use_context::<ChromeLayout>() {
        Some(layout) => layout.narrow,
        None => create_memo(|| false),
    }
}

#[component]
pub(crate) fn ChromeRoot(#[prop(children)] content: Build<NodeId>) -> NodeId {
    view! {
        <Container>|_size: ReadSignal<Vec2>| {
            provide_context(ChromeLayout {
                narrow: narrower_than(NARROW_WIDTH),
            });
            content.call()
        }</Container>
    }
}
