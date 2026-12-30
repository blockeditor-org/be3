use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::SearchListApi;

#[test]
fn the_pointer_and_the_keys_of_a_search_list_move_one_highlight() {
    let _root = crate::reactive::RootScope::new();
    let list = ComponentRef::<SearchListApi<String>>::new();
    let document = build_node(move || {
        let items = (0..4).map(|at| CommandPaletteItem {
            key: at.to_string(),
            title: format!("Item {at}"),
            ..CommandPaletteItem::default()
        });
        view! {
            <SearchList
                api={list}
                items={items.collect::<Vec<_>>()}
                focused=true
                on_select={|_: String| {}}
            />
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let lit = |harness: &mut Harness| {
        let filled = highlights(harness);
        let [at] = filled.as_slice() else {
            panic!("one row is lit, not {}", filled.len());
        };
        let shown = list.get().shown();
        let row = shown.into_iter().find(|key| {
            let row = harness.rect(list.get().row(key).unwrap());
            (row.top()..row.bottom()).contains(at)
        });
        assert_eq!(row, list.get().highlighted());
        row.unwrap()
    };
    assert_eq!(lit(&mut harness), "0");

    let over = harness.center(list.get().row(&"2".to_owned()).unwrap());
    harness.frame(vec![Input::PointerMoved(over)]);
    assert_eq!(lit(&mut harness), "2");
    harness.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        lit(&mut harness),
        "3",
        "the pointer that rests lights nothing"
    );
    harness.frame(vec![Input::PointerMoved(over + Vec2::new(1.0, 0.0))]);
    assert_eq!(lit(&mut harness), "2", "until it moves");
    harness.frame(vec![Input::PointerMoved(pos2(2.0, VIEWPORT.y - 2.0))]);
    assert_eq!(lit(&mut harness), "2", "and it stays as the pointer leaves");
}
