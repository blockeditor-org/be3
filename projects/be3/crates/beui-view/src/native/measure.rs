use beui_core::current::with_document;
use beui_tree::reactive::{ReadSignal, tracking};
use beui_types::{NodeId, Rect};

pub(crate) use beui_core::base::text::LaidText as TextGeometry;

pub(crate) fn measure(node: NodeId) -> ReadSignal<Option<Rect>> {
    with_document(|document| document.watch_measure(node))
}

pub(crate) fn window_rect(node: NodeId) -> Option<Rect> {
    with_document(|document| document.node_rect(node))
}

pub(crate) fn visible_rect(node: NodeId) -> Option<Rect> {
    with_document(|document| document.visible_rect(node))
}

pub(crate) fn follow_window_rect(node: NodeId) -> Option<Rect> {
    if tracking() {
        for follow in with_document(|document| document.follow(node)) {
            follow.track();
        }
    }
    window_rect(node)
}

pub(crate) fn measure_text(node: NodeId) -> ReadSignal<Option<TextGeometry>> {
    with_document(|document| document.watch_measure_text(node))
}
