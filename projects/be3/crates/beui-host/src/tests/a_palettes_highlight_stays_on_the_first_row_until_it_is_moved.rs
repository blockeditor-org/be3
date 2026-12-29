use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_palettes_highlight_stays_on_the_first_row_until_it_is_moved() {
    let _root = crate::reactive::RootScope::new();
    let item = |key: &str| CommandPaletteItem {
        key: key.to_owned(),
        title: key.to_owned(),
        ..CommandPaletteItem::default()
    };
    let listed = create_signal(vec![item("plum")]);
    let chosen = create_signal(Vec::<String>::new());
    let document = build_node(move || {
        view! {
            <CommandPalette
                open={create_signal(true)}
                items={CommandPaletteItems::list(move || listed.get())}
                on_select={move |key: String| chosen.update(|chosen| chosen.push(key))}
            />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    listed.set(vec![item("apple"), item("pear"), item("plum")]);
    harness.frame(Vec::new());
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.frame(Vec::new());
    listed.update(|listed| listed.insert(0, item("fig")));
    harness.frame(Vec::new());
    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(
        chosen.get_untracked(),
        ["pear"],
        "it moved to the apple that came before the plum, and from there one down, where it stays"
    );
}
