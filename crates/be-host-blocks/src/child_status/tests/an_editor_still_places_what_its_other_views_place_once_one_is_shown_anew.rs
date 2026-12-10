use super::*;

/// A workspace places the file tree in its Files tab's view and a canvas in its editors' view:
/// the root showing the editors' view anew, as it does once the canvas opens there, leaves the
/// file tree placed by the workspace, so a block the file tree opens goes to the workspace
/// rather than past it to the session's editor (`placing::handler`).
#[test]
fn an_editor_still_places_what_its_other_views_place_once_one_is_shown_anew() {
    let workspace = (1, 2);
    let (files_view, editors_view) = ((1, 2, 10), (1, 2, 11));
    let (file_tree, canvas) = ((3, 4), (5, 6));
    let mut placed = Placed::default();
    placed.show(files_view, vec![shown_in(1, file_tree.0, file_tree.1)]);
    placed.show(editors_view, vec![shown_in(2, canvas.0, canvas.1)]);
    assert_eq!(placed.placers.get(&file_tree), Some(&workspace));
    assert_eq!(placed.placers.get(&canvas), Some(&workspace));

    placed.show(editors_view, Vec::new());
    assert_eq!(
        placed.placers.get(&file_tree),
        Some(&workspace),
        "the Files tab's view still places the file tree"
    );
    assert_eq!(
        placed.placers.get(&canvas),
        None,
        "the canvas is placed no more"
    );
}
