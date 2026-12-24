use super::*;
use crate::reactive::*;
use crate::styled::*;

fn item(key: &str, group: &str) -> CommandPaletteItem {
    CommandPaletteItem {
        key: key.to_owned(),
        title: key.to_owned(),
        group: group.to_owned(),
        ..CommandPaletteItem::default()
    }
}

#[test]
fn a_search_list_heads_its_groups_until_something_is_typed() {
    let _root = crate::reactive::RootScope::new();
    let chosen = create_signal(Vec::<String>::new());
    let items = vec![
        item("Note", "Common"),
        item("Text", "Common"),
        item("Table", "All blocks"),
    ];
    let document = build_node(move || {
        view! {
            <SearchList
                items
                focused=true
                id="list"
                on_select={move |key: String| chosen.update(|chosen| chosen.push(key))}
            />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let row = |harness: &Harness, key: &str| {
        let row = harness.document().find_test_id(&format!("list.item.{key}"));
        row.map(|row| harness.rect(row))
    };
    let (note, text, table) = (
        row(&harness, "Note").unwrap(),
        row(&harness, "Text").unwrap(),
        row(&harness, "Table").unwrap(),
    );
    assert_eq!(text.top(), note.bottom(), "a group's items lie together");
    assert!(table.top() > text.bottom(), "the next group has a heading");

    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        chosen.get_untracked(),
        ["Table"],
        "the arrows pass over the headings"
    );

    harness.type_text("t");
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let mut shown: Vec<_> = ["Note", "Text", "Table"]
        .iter()
        .filter_map(|key| row(&harness, key))
        .collect();
    shown.sort_by(|a, b| a.top().total_cmp(&b.top()));
    assert!(
        shown
            .windows(2)
            .all(|pair| pair[1].top() == pair[0].bottom()),
        "what answers is under no headings: {shown:?}"
    );
}
