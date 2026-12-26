use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_searchs_home_and_end_are_its_fields_with_shift_or_nothing_found() {
    let _root = crate::reactive::RootScope::new();
    let query = create_signal(String::new());
    let document = build_node(move || {
        let items = vec![CommandPaletteItem {
            key: "note".to_owned(),
            title: "Note".to_owned(),
            ..CommandPaletteItem::default()
        }];
        view! {
            <SearchList items query focused=true on_select={|_: String| {}} />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    harness.type_text("not");
    harness.key(Key::Home, Modifiers::SHIFT);
    harness.type_text("n");
    assert_eq!(
        query.get_untracked(),
        "n",
        "Shift+Home selects what is typed"
    );

    harness.type_text("xy");
    harness.key(Key::Home, Modifiers::NONE);
    harness.type_text("z");
    assert_eq!(
        query.get_untracked(),
        "znxy",
        "with nothing found Home goes to the start of the field"
    );
}
