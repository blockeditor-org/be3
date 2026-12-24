use beui::dock::DockTabControl;
use beui::native::Document;
use beui::reactive::*;
use beui::{NodeId, Rect, WindowId};

/// What `stacked` gives of a window, bottom first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placed<T> {
    /// Something placed in the document.
    Child(T),
    /// Something the document draws over all placed before it.
    Cover(Rect),
}

/// What is placed in `window` of `document`, each `placed` by its node, among what the document
/// draws over it.
pub fn stacked<T>(
    document: &Document,
    window: WindowId,
    placed: impl IntoIterator<Item = (Option<NodeId>, T)>,
) -> Vec<Placed<T>> {
    let mut placed: Vec<(Vec<usize>, T)> = placed
        .into_iter()
        .map(|(node, child)| {
            let order = node.map(|node| document.paint_order(node));
            (order.unwrap_or_default(), child)
        })
        .collect();
    placed.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut covers = document.overlay_layers(window).into_iter().peekable();
    let mut stacked = Vec::new();
    for (order, child) in placed {
        while let Some((_, rect)) = covers.next_if(|(cover, _)| *cover < order) {
            stacked.push(Placed::Cover(rect));
        }
        stacked.push(Placed::Child(child));
    }
    stacked.extend(covers.map(|(_, rect)| Placed::Cover(rect)));
    stacked
}

/// Counts the times the dock gives `tab` the keyboard, or brings its window forward, while what it
/// shows of another document `takes` it and this one keeps it nowhere (`trapped`): each is an ask
/// that what it shows take the keyboard.
pub fn keyboard_asks(
    tab: DockTabControl,
    takes: Memo<bool>,
    trapped: impl Fn() -> bool + 'static,
) -> Memo<u64> {
    let given = create_memo(move || {
        let given = tab.keyboard().map(|count| (false, count));
        let forward = tab.brought_forward().map(|count| (true, count));
        given.into_iter().chain(forward).collect::<Vec<_>>()
    });
    let asks = create_signal(0_u64);
    let asked = StoredCell::new(Vec::<(bool, u64)>::new());
    create_effect(move || {
        let given = given.get();
        if !takes.get() {
            return;
        }
        let held = asked.replace(given.clone());
        let trapped = trapped()
            || beui::native::try_with_document(|document| document.layers().takes_keyboard())
                .unwrap_or(false);
        if !trapped && given.iter().any(|given| !held.contains(given)) {
            untrack(|| asks.update(|asks| *asks += 1));
        }
    });
    create_memo(move || asks.get())
}
