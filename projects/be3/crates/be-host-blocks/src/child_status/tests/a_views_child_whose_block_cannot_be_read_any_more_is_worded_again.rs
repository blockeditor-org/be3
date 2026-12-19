use super::*;

/// A view's child whose block's error (a revision that cannot be read) changes after the root
/// showed it is worded again as it changes, as be-host words its own children each frame; one
/// shown for the first time was worded with its error then, and one that did not change is not.
#[test]
fn a_views_child_whose_block_cannot_be_read_any_more_is_worded_again() {
    let (preview, other) = ((1, 2, 10), (1, 2, 11));
    let (previewed, kept) = (Uuid::from_u128(7), Uuid::from_u128(8));
    let mut placed = Placed::default();
    placed.show(preview, vec![shown_in(1, 3, 4)]);
    placed.show(other, vec![shown_in(2, 5, 6)]);
    let block_of = |shown: &be_wasm_stack_api::OpenedIn| match shown.editor {
        4 => Some(previewed),
        6 => Some(kept),
        _ => None,
    };
    let (changed, told) = placed.errors_changed(&Default::default(), block_of, |_| None);
    assert!(
        changed.is_empty(),
        "children first shown were worded with their errors"
    );

    let unreadable =
        |block: Uuid| (block == previewed).then(|| "This file cannot be previewed.".to_owned());
    let (changed, told) = placed.errors_changed(&told, block_of, unreadable);
    assert_eq!(
        changed,
        vec![preview],
        "only the view whose child's block cannot be read"
    );
    let (changed, _) = placed.errors_changed(&told, block_of, unreadable);
    assert!(
        changed.is_empty(),
        "once told, it is not worded again until it changes"
    );
}
