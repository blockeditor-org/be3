use super::*;
use crate::joined_key;

#[test]
fn going_back_leaves_the_whole_document_a_tab_is_in_unless_it_stays_there() {
    let [files, document, first, second] = [1, 2, 10, 11].map(TabId::new);
    let mut state = DockState::default();
    state.reconcile(&spec(pane("main", &[1, 2])));
    state.show(files);
    state
        .host_group(
            document,
            &joined_key(document),
            &pane("joined:2/inner", &[10, 11]),
            None,
        )
        .expect("the hosted dock declares tabs");

    state.show(second);
    let visit = state
        .back()
        .expect("the document was opened from the files");
    assert_eq!(visit.from, files);
    assert_eq!(
        state.left_going_back(visit),
        (document, vec![first, second]),
        "from a tab of a document's own dock to outside it, the document is left"
    );

    state.show(first);
    let visit = state.back().expect("its other tab was shown before");
    assert_eq!(visit.from, second);
    assert_eq!(
        state.left_going_back(visit),
        (first, vec![first]),
        "between two of its tabs, only the tab is"
    );
}
