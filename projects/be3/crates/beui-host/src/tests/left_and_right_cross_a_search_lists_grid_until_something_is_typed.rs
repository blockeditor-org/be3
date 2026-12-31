use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::SearchListApi;

#[test]
fn left_and_right_cross_a_search_lists_grid_until_something_is_typed() {
    let _root = crate::reactive::RootScope::new();
    let list = ComponentRef::<SearchListApi<String>>::new();
    let query = create_signal(String::new());
    let document = build_node(move || {
        let items = ["ab", "ac", "ad", "ae"].map(|key| CommandPaletteItem {
            key: key.to_owned(),
            title: key.to_owned(),
            ..CommandPaletteItem::default()
        });
        view! {
            <SearchList
                api={list}
                items={items.to_vec()}
                query
                columns=2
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

    assert_eq!(press(&mut harness, Key::ArrowRight), "ac");
    harness.type_text("a");
    harness.settle();
    assert_eq!(press(&mut harness, Key::ArrowLeft), "ab");
    harness.type_text("x");
    harness.settle();
    assert_eq!(query.get_untracked(), "xa", "Left moved the caret");
    harness.key(Key::Backspace, Modifiers::NONE);
    harness.settle();
    let over = harness.center(list.get().row(&"ac".to_owned()).unwrap());
    harness.frame(vec![Input::PointerMoved(over)]);
    assert_eq!(
        press(&mut harness, Key::ArrowLeft),
        "ac",
        "the pointer leaves them to the caret"
    );

    assert_eq!(press(&mut harness, Key::ArrowDown), "ae");
    assert_eq!(
        press(&mut harness, Key::ArrowLeft),
        "ad",
        "now it goes across"
    );
    assert_eq!(
        press(&mut harness, Key::ArrowLeft),
        "ad",
        "to its row's end"
    );
    harness.type_text("b");
    harness.settle();
    assert_eq!(query.get_untracked(), "ba", "and the caret stayed");
}
