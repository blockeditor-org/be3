use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 20.0;

/// An animation running in a row that is handed on finishes while the row is still its item's, and
/// what the row tells runs once for the next item, with the row's own state begun anew.
#[test]
fn a_row_handed_on_ends_what_its_last_item_had_going_as_that_items() {
    let _root = crate::reactive::RootScope::new();
    let finished = store(std::cell::RefCell::new(Vec::<usize>::new()));
    let told = store(std::cell::RefCell::new(Vec::<(usize, bool)>::new()));
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <PlainScroll @node_ref=&scroll>
                <VirtualList value={indices(500)} item_size=ROW>|item: ReadSignal<usize>| {
                    let marked = create_signal(false);
                    on_handed_on(move || marked.set(false));
                    let fade = create_animation(
                        |_| true,
                        move || finished.value().borrow_mut().push(item.get_untracked()),
                    );
                    create_effect(move || {
                        told.value().borrow_mut().push((item.get(), marked.get()));
                    });
                    if item.get_untracked() < 5 {
                        marked.set(true);
                        fade.start();
                    }
                    view! {
                        <Frame height=ROW />
                    }
                }</VirtualList>
            </PlainScroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.advance(Duration::from_millis(16));
    harness.frame(Vec::new());
    assert!(finished.value().borrow().is_empty(), "they still run");
    told.value().borrow_mut().clear();

    for to in [200, 100, 300] {
        let to = to as f32 * ROW;
        harness.document_mut().set_scroll_offset(scroll.get(), to);
        harness.frame(Vec::new());
    }
    let mut finished = finished.value().borrow().clone();
    finished.sort_unstable();
    assert_eq!(finished, [0, 1, 2, 3, 4], "each once, as its own item's");
    let told = told.value().borrow().clone();
    assert!(told.len() > 30, "rows were handed on");
    for (at, (item, marked)) in told.iter().enumerate() {
        assert!(!marked, "item {item} is told with the last one's mark");
        assert!(
            !told[..at].contains(&(*item, false)),
            "{item} is told twice"
        );
    }
}
