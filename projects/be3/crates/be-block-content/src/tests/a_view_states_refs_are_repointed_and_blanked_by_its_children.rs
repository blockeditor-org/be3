use crate::{BlockContent, ChildChange, EditorView, LiveEdit, Root, ViewRef, ViewStateKind};
use be_wasm_schema::Schema;
use uuid::Uuid;

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Tabs {
    shown: Vec<ViewRef>,
    focused: Option<ViewRef>,
    scrolled: u32,
}

impl ViewStateKind for Tabs {
    const ID: Uuid = Uuid::from_u128(1);
}

fn edited<C: LiveEdit + Clone>(start: &C, edits: impl IntoIterator<Item = C::Op>) -> C {
    let mut content = start.clone();
    for edit in edits {
        content.apply(&edit);
    }
    content
}

#[test]
fn a_view_states_refs_are_repointed_and_blanked_by_its_children() {
    let (content, first, second, copy) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    let start = EditorView::document(Some(content));
    let tabs = Tabs {
        shown: vec![ViewRef::new(first), ViewRef::new(second)],
        focused: Some(ViewRef::new(second)),
        scrolled: 7,
    };
    let view = edited(
        &start,
        start
            .root()
            .set_view_state(None, Some(&tabs), 10, Uuid::new_v4())
            .expect("encodes"),
    );
    assert_eq!(view.root().view_state::<Tabs>(), Some(Ok(tabs)));
    assert_eq!(
        view.root().stored(Tabs::ID).expect("kept").references(),
        [first, second, second]
    );
    assert_eq!(
        view.references().len(),
        3,
        "a block named twice is one reference"
    );

    let replaced = edited(
        &view,
        EditorView::child_edit(
            &view,
            ChildChange::Replace {
                old: first,
                new: copy,
            },
            0,
        ),
    );
    let deleted = edited(
        &replaced,
        EditorView::child_edit(&replaced, ChildChange::Delete(second), 0),
    );

    let read = deleted
        .root()
        .view_state::<Tabs>()
        .expect("still kept")
        .expect("still readable");
    assert_eq!(
        read.shown
            .iter()
            .map(|shown| shown.block())
            .collect::<Vec<_>>(),
        [Some(copy), None]
    );
    assert_eq!(read.focused.and_then(ViewRef::block), None);
    assert_eq!(read.scrolled, 7);
    assert_eq!(deleted.references().len(), 2);
    let held = deleted.root();
    let kept = held.state.first().expect("still kept");
    assert!(kept.state.stamp().time() > 10);
}
