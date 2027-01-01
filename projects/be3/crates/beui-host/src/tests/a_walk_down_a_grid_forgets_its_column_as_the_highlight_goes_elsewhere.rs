use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::SearchListApi;

#[test]
fn a_walk_down_a_grid_forgets_its_column_as_the_highlight_goes_elsewhere() {
    let _root = crate::reactive::RootScope::new();
    let list = ComponentRef::<SearchListApi<String>>::new();
    let document = build_node(move || {
        let items = ["a", "b", "c", "d"].map(|key| CommandPaletteItem {
            key: key.to_owned(),
            title: key.to_owned(),
            ..CommandPaletteItem::default()
        });
        view! {
            <SearchList
                api={list}
                items={items.to_vec()}
                columns=3
                focused=true
                on_select={|_: String| {}}
            />
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let press = |harness: &mut Harness, key: Key| {
        harness.key(key, Modifiers::NONE);
        harness.settle();
        list.get().highlighted().unwrap_or_default()
    };
    let point = |harness: &mut Harness, key: &str| {
        let at = harness.center(list.get().row(&key.to_owned()).unwrap());
        harness.frame(vec![Input::PointerMoved(at)]);
    };
    press(&mut harness, Key::ArrowRight);
    assert_eq!(press(&mut harness, Key::ArrowRight), "c");
    assert_eq!(press(&mut harness, Key::ArrowDown), "d");
    assert_eq!(
        press(&mut harness, Key::ArrowUp),
        "c",
        "the column it is in"
    );

    assert_eq!(press(&mut harness, Key::ArrowDown), "d");
    point(&mut harness, "b");
    point(&mut harness, "d");
    assert_eq!(press(&mut harness, Key::ArrowUp), "a", "above it");
}
