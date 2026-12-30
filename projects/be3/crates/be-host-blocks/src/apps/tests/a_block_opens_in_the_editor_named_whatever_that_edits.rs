use super::*;

#[test]
fn a_block_opens_in_the_editor_named_whatever_that_edits() {
    let editors = [1, 2].map(Uuid::from_u128);
    let types = [11, 12].map(Uuid::from_u128);
    let named = |n: usize| {
        let (id, edits) = (editors[n], types[n]);
        format!(
            r#""e{n}": {{"id": "{id}", "edits": "{edits}", "display_name": "E", "icon": "\ue121",
                "interaction": "Live", "resize": "Both", "views": ["Main"],
                "capabilities": {{"rotation": false, "preserve_aspect_ratio": false}}}}"#
        )
    };
    let app = be_sdk_manifest::manifest_from_json(&format!(
        r#"{{"id": "be3.two", "name": "Two", "version": "0.1.0", "entry_point": "two.wasm", "editors": {{{}, {}}}}}"#,
        named(0),
        named(1),
    ));
    let apps = [Arc::new(app.expect("a manifest"))];
    let block = EditorBlock {
        id: Uuid::from_u128(21),
        block_type: types[0],
        view_block: None,
    };
    let opens = |named| editor_app(&apps, block, named).map(|(_, editor)| editor);
    assert_eq!(opens(None), Some(editors[0]));
    assert_eq!(opens(Some(editors[1])), Some(editors[1]));
    assert_eq!(opens(Some(Uuid::from_u128(3))), Some(editors[0]));
}
