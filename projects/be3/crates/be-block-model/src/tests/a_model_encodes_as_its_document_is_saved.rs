use super::*;

/// A model is a be-wasm-schema type, whose bytes are those its document is saved as.
#[test]
fn a_model_encodes_as_its_document_is_saved() {
    let document = board();
    let root = document.root();
    let stored = crate::read_stored(&document.to_bytes()).expect("the bytes read");
    assert_eq!(be_wasm_schema::encode(&root).expect("it encodes"), stored);
    assert_eq!(be_wasm_schema::decode::<Board>(&stored), Ok(root));
    // Described as the bytes are, so a dump names every field.
    let dumped = be_wasm_schema::dump_as::<Board>(&stored).expect("it dumps");
    for named in ["title", "columns", "cards", "review"] {
        assert!(dumped.contains(named), "{named} is not in {dumped}");
    }
}
