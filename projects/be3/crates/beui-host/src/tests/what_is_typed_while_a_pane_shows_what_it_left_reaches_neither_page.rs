use super::*;

/// Types into the files, presses the tab after them, whose page `slow` is slow to open, and types
/// until and once it is whole: what each page then holds.
fn typed_across(mut pages: Stack, slow: u64) -> [String; 3] {
    let typed = |pages: &Stack| {
        let typed = pages.typed.get_untracked();
        [1, 2, 3].map(|id| typed.get(&id).cloned().unwrap_or_default())
    };
    pages.change(|pages| pages.layout.show(&FILES));
    let field = pages.harness.center(pages.harness.find("field.1"));
    pages.harness.click(field);
    pages.harness.type_text("a");
    let files = pages.harness.rect(pages.harness.find("dock.tab.1"));
    let next = pos2(files.right() + 30.0, files.center().y);
    pages.harness.click(next);
    assert_eq!(pages.shown().last(), Some(&1), "the files over the page");
    pages.harness.type_text("b");
    pages.harness.frame(Vec::new());
    pages.harness.type_text("c");
    assert_eq!(typed(&pages), ["a", "", ""]);
    pages.change(|pages| pages.whole.update(|whole| whole.push(slow)));
    assert!(!pages.shown().contains(&1));
    pages.harness.type_text("d");
    typed(&pages)
}

/// The page taking the pane has the keyboard from the first letter it is seen with, and none before.
#[test]
fn what_is_typed_while_a_pane_shows_what_it_left_reaches_neither_page() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.open(2, false);
    assert_eq!(typed_across(pages, 2), ["a", "d", ""]);

    // A group with one page that is slow, whose other one has its field at once.
    let mut pages = self::pages(vec2(1200.0, 600.0));
    pages.open(2, true);
    pages.opens_in.set(Some(dock::DockOpensIn::Beside(2)));
    pages.open(3, false);
    assert_eq!(typed_across(pages, 3).concat(), "ad");
}
