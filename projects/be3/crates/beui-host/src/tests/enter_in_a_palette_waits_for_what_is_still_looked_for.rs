use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn enter_in_a_palette_waits_for_what_is_still_looked_for() {
    let _root = crate::reactive::RootScope::new();
    let pending = create_signal(true);
    let chosen = create_signal(Vec::<String>::new());
    let document = build_node(move || {
        // Ranked by whoever finds them, so listed whatever is typed.
        let items = CommandPaletteItems::list(vec![CommandPaletteItem {
            key: "plum".to_owned(),
            title: "Plum".to_owned(),
            ranked: Some(1),
            ..CommandPaletteItem::default()
        }]);
        view! {
            <CommandPalette
                open={create_signal(true)}
                items
                pending
                on_select={move |key: String| chosen.update(|chosen| chosen.push(key))}
            />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.type_text("quince");
    harness.frame(Vec::new());
    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(
        chosen.get_untracked(),
        Vec::<String>::new(),
        "the row is of the text before"
    );

    pending.set(false);
    harness.frame(Vec::new());
    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(chosen.get_untracked(), ["plum"]);
}
