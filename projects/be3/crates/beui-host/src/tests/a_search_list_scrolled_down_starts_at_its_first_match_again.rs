use super::*;
use crate::reactive::*;
use crate::styled::*;

fn item(key: String) -> CommandPaletteItem {
    CommandPaletteItem {
        title: key.clone(),
        key,
        ..CommandPaletteItem::default()
    }
}

/// What is typed next shows its matches from the first, wherever the list was scrolled to, and so
/// do better ones that are found later and come above those shown.
#[test]
fn a_search_list_scrolled_down_starts_at_its_first_match_again() {
    let _root = crate::reactive::RootScope::new();
    let numbered = |name: &'static str| (0..60).map(move |at| item(format!("{name} {at:02}")));
    let listed = create_signal(numbered("plum").collect::<Vec<_>>());
    let document = build_node(move || {
        view! {
            <SearchList items={listed} focused=true id="list" />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let shown = |harness: &Harness, key: &str| {
        let row = harness
            .document()
            .find_test_id(&format!("list.item.{key}"))
            .map(|row| harness.rect(row));
        let field = harness.rect(harness.document().find_test_id("list.search").unwrap());
        row.is_some_and(|row| row.top() >= field.bottom() && row.bottom() <= field.bottom() + 360.0)
    };
    let to_the_end = |harness: &mut Harness| {
        for _ in 0..59 {
            harness.key(Key::ArrowDown, Modifiers::NONE);
        }
        harness.frame(Vec::new());
        harness.frame(Vec::new());
    };
    assert!(shown(&harness, "plum 00"));
    to_the_end(&mut harness);
    assert!(shown(&harness, "plum 59") && !shown(&harness, "plum 00"));

    harness.type_text("p");
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(shown(&harness, "plum 00"), "typed text starts at its first");

    listed.update(|listed| {
        listed.splice(0..0, (0..60).map(|at| item(format!("p {at:02}"))));
    });
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert!(shown(&harness, "p 00"), "better ones came above it");
}
