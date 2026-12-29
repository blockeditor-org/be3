use super::*;

/// The files' field is typed in as a program opens a document, then another in the same tab: what is
/// typed goes on in the files.
#[test]
fn a_document_opened_beside_the_files_leaves_them_the_keyboard() {
    let mut pages = pages(vec2(1200.0, 600.0));
    pages.opens_beside(10..11);
    let tab = pages.harness.center(pages.harness.find("dock.tab.10"));
    pages.harness.drag(tab, pos2(1190.0, 300.0));
    pages.harness.settle();
    pages
        .harness
        .click(pages.harness.center(pages.harness.find("field.1")));
    pages.harness.type_text("a");
    for (page, more) in [(11, "b"), (12, "c")] {
        pages.opens_beside(page..page + 1);
        pages.harness.settle();
        assert!(pages.left(page).is_some_and(|left| left > 500.0));
        pages.harness.type_text(more);
    }
    assert_eq!(
        [1, 10, 11, 12].map(|id| holds(&pages, id)),
        ["abc", "", "", ""]
    );
}
