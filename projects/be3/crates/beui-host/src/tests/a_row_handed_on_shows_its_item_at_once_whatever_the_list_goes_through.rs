use super::*;
use crate::primitives::*;
use crate::reactive::*;
use std::collections::BTreeMap;

const ESTIMATE: f32 = 20.0;

fn height(item: usize) -> f32 {
    16.0 + ((item * 37) % 9) as f32 * 7.0
}

/// Uneven rows that are scrolled, sorted, taken away, added to and changed in turn show in every
/// frame each its own item, at its own height and below the one before it, and what a row was
/// moving for its last item does not go on for the next.
#[test]
fn a_row_handed_on_shows_its_item_at_once_whatever_the_list_goes_through() {
    let _root = crate::reactive::RootScope::new();
    let keys = create_signal(indices(300));
    let grown = create_signal(0usize);
    let tall = move |item: usize| height(item) + if grown.get() > item % 7 { 9.0 } else { 0.0 };
    let scroll = NodeRef::new();
    let shown = StoredCell::new(0usize);
    // Where each row is that eases to a place its item says.
    let eased = store(std::cell::RefCell::new(BTreeMap::<usize, f32>::new()));
    let document = build_node(move || {
        view! {
            <PlainScroll @node_ref=&scroll>
                <VirtualList value={keys} item_size=ESTIMATE>|item: ReadSignal<usize>| {
                    shown.set(shown.get() + 1);
                    let place = create_signal(item.get_untracked() as f32);
                    let animation = create_animation(
                        move |_| {
                            place.set(place.get_untracked() + 0.01);
                            true
                        },
                        move || place.set(item.get_untracked() as f32),
                    );
                    create_effect_on_change(move || item.get(), move |_, _| animation.start());
                    create_effect(move || {
                        eased.value().borrow_mut().insert(item.get(), place.get());
                    });
                    view! {
                        <Frame
                            height={create_memo(move || tall(item.get()))}
                            @test_id={move || format!("item.{}", item.get())}
                        >
                            <Text>{create_memo(move || format!("item {}", item.get()))}</Text>
                        </Frame>
                    }
                }</VirtualList>
            </PlainScroll>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let mut random = 7u64;
    let mut any = |below: usize| {
        random = random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (random >> 33) as usize % below
    };
    for step in 0..400 {
        let offset = harness.document().scroll_offset(scroll);
        let to = match any(6) {
            0 => any(9000) as f32,
            _ => (offset + any(240) as f32 - 100.0).max(0.0),
        };
        harness.document_mut().set_scroll_offset(scroll, to);
        let (change, at, onto) = (any(12), any(200), any(200));
        with_installed(harness.document_mut(), || match change {
            0 => keys.update(|keys| keys.reverse()),
            1 => keys.update(|keys| {
                let moved = keys.remove(at);
                keys.insert(onto, moved);
            }),
            2 => keys.update(|keys| drop(keys.drain(at..at + 5))),
            3 => keys.update(|keys| {
                keys.splice(at..at, (0..5).map(|new| 1000 + step * 5 + new))
                    .for_each(drop)
            }),
            4 => grown.set(at % 8),
            _ => {}
        });
        harness.advance(Duration::from_millis(16));
        harness.frame(Vec::new());
        shows_its_items(&harness, &keys.get_untracked(), &|item| {
            untrack(|| tall(item))
        });
        for (item, place) in eased.value().borrow().iter() {
            assert_eq!(*place, *item as f32, "a row jumps to its item's place");
        }
    }
    assert!(shown.get() < 60, "{} rows were built", shown.get());
}

fn shows_its_items(harness: &Harness, keys: &[usize], tall: &dyn Fn(usize) -> f32) {
    let mut rows = Vec::<(Rect, usize)>::new();
    let document = harness.document();
    for item in keys {
        let row = document.find_test_id(&format!("item.{item}"));
        if let Some(rect) = row.and_then(|row| document.node_rect(row)) {
            rows.push((rect, *item));
        }
    }
    rows.sort_by(|a, b| a.0.min.y.total_cmp(&b.0.min.y));
    assert!(!rows.is_empty(), "rows are shown");
    let first = keys
        .iter()
        .position(|key| *key == rows[0].1)
        .expect("it is of the list");
    for (index, pair) in rows.windows(2).enumerate() {
        assert_eq!(
            pair[1].1,
            keys[first + index + 1],
            "in the order of the list"
        );
        let apart = pair[1].0.min.y - pair[0].0.min.y;
        assert!(
            (apart - tall(pair[0].1)).abs() < 0.6,
            "{} is {apart} tall",
            pair[0].1
        );
    }
}
