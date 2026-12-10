use super::*;

/// The type a viewer app and a drawing app both edit.
const SKETCH: &str = "736b6574-6368-2d62-6c6f-636b2d000001";

fn app(
    id: &str,
    editor: &str,
    exporters: &str,
    types: &str,
) -> std::sync::Arc<be_sdk_manifest::AppManifest> {
    std::sync::Arc::new(
        be_sdk_manifest::manifest_from_json(&format!(
            r#"{{"id":"{id}","name":"{id}","version":"0.1.0","editors":{{"sketch":{{"id":"{editor}","edits":"{SKETCH}","display_name":"Sketch","icon":"\ue0ef"{exporters}}}}},"block_types":{{{types}}},"entry_point":"{id}.wasm"}}"#
        ))
        .expect("the manifest reads"),
    )
}

#[test]
fn a_types_blocks_are_exported_by_its_first_editor_with_the_exporter_or_named_in_why_not() {
    // The Export dialog and an artifact take the same editor: the first of the type's that
    // declares the exporter, past one that does not, and say the type's name where none does.
    let viewer = app(
        "be3.viewer",
        "11111111-1111-4111-8111-111111111111",
        r#","views":["Main"]"#,
        &format!(
            r#""sketch":{{"id":"{SKETCH}","display_name":"Sketch","icon":"\ue0ef","module":"sketch_types.wasm"}}"#
        ),
    );
    let drawing = app(
        "be3.drawing",
        "22222222-2222-4222-8222-222222222222",
        r#","views":["Main","ArtifactSettings"],"exporters":{"png":{"label":"PNG image"}}"#,
        "",
    );
    let manifests = [viewer, drawing];
    let sketch = Uuid::parse_str(SKETCH).expect("a uuid");
    let drawn = Uuid::parse_str("22222222-2222-4222-8222-222222222222").expect("a uuid");
    let dialog = crate::dialogs::exporting(&manifests, sketch, "png")
        .map(|(app, editor)| (app.identity.id.clone(), editor));
    assert_eq!(dialog, Some(("be3.drawing".to_owned(), drawn)));
    let artifact = artifact_editor(&manifests, sketch, "png")
        .map(|(app, editor)| (app.identity.id.clone(), editor));
    assert_eq!(artifact, Ok(("be3.drawing".to_owned(), drawn)));
    assert_eq!(
        artifact_editor(&manifests, sketch, "svg").map(|(_, editor)| editor),
        Err("Sketch blocks are not exported as \"svg\"".to_owned())
    );
}
