use super::*;

/// As the files or the settings are, with a page opened from a link in them.
#[test]
fn a_document_that_does_not_close_is_listed_with_those_opened_in_its_tab() {
    let mut stack = stack();
    stack.harness.resize(PHONE_VIEWPORT);
    stack.opens_in.set(Some(dock::DockOpensIn::After(FILES)));
    stack.open(2, true);
    stack.harness.settle();
    let nodes = stack.harness.accessible();
    let is_title = |node: &&accesskit::Node| node.author_id() == Some("dock.switch");
    let title = nodes.iter().find(is_title).expect("the bar has a title");
    assert_eq!(title.description(), Some("Document 2 of 2"));
    assert_eq!(title.is_expanded(), Some(false));

    let at = stack.title();
    stack.harness.click(at);
    stack.harness.settle();
    let document = stack.harness.document();
    let listed = |id: &str| document.find_test_id(id).is_some();
    assert!(listed("dock.switcher.tab.1") && listed("dock.switcher.tab.2"));
    let closes = |page: u64| listed(&format!("dock.switcher.close.{page}"));
    assert_eq!([1, 2].map(closes), [false, true]);
}
