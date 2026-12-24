use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_palette_says_nothing_matches_once_nothing_is_pending() {
    let _root = crate::reactive::RootScope::new();
    let pending = create_signal(true);
    let document = build_node(move || {
        let items = CommandPaletteItems::list(Vec::<CommandPaletteItem>::new());
        view! {
            <CommandPalette open={create_signal(true)} items pending on_select={|_: String| {}} />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let says = |harness: &Harness| {
        harness
            .accessible()
            .into_iter()
            .filter(|node| {
                [node.label(), node.value()]
                    .into_iter()
                    .flatten()
                    .any(|said| said.starts_with("Nothing matches"))
            })
            .count()
    };
    harness.type_text("quince");
    harness.frame(Vec::new());
    assert_eq!(says(&harness), 0, "what is typed is still looked for");

    pending.set(false);
    harness.frame(Vec::new());
    assert_eq!(says(&harness), 2, "shown, and announced");
}
