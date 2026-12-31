use crate::{EditorView, ViewState, ViewStateKind};
use be_wasm_schema::Schema;
use uuid::Uuid;

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Scrolled(u32);

impl ViewStateKind for Scrolled {
    const ID: Uuid = Uuid::from_u128(1);
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Zoomed(String);

impl ViewStateKind for Zoomed {
    const ID: Uuid = Uuid::from_u128(2);
}

#[test]
fn a_view_state_is_written_read_and_skipped_when_unchanged() {
    let client = Uuid::new_v4();
    let mut view = EditorView::document(None);
    assert_eq!(view.root().view_state::<Scrolled>(None), None);

    let edit = view
        .root()
        .set_view_state(None, Some(&Scrolled(3)), 1, client);
    view.apply(&edit.expect("encodes").expect("a change"));
    let edit = view
        .root()
        .set_view_state(None, Some(&Zoomed("docs".into())), 1, client);
    view.apply(&edit.expect("encodes").expect("a change"));
    assert_eq!(
        view.root().view_state::<Scrolled>(None),
        Some(Ok(Scrolled(3)))
    );
    assert_eq!(
        view.root().view_state::<Zoomed>(None),
        Some(Ok(Zoomed("docs".into()))),
        "each kind is its own entry"
    );
    assert_eq!(
        view.root()
            .set_view_state(None, Some(&Scrolled(3)), 2, client),
        Ok(None),
        "the value kept already is not written again"
    );

    view.apply(
        &view
            .root()
            .set_view_state::<Scrolled>(None, None, 2, client)
            .expect("encodes")
            .expect("a change"),
    );
    assert_eq!(view.root().view_state::<Scrolled>(None), None);

    let unreadable = ViewState {
        bytes: vec![0xff, 0xff, 0xff],
    };
    view.apply(
        &view
            .root()
            .put_stored(Zoomed::ID, Some(&unreadable), 3, client),
    );
    assert!(
        matches!(view.root().view_state::<Zoomed>(None), Some(Err(_))),
        "what cannot be read is an error, not nothing"
    );
}
