use super::*;

#[test]
fn an_app_linked_against_a_library_runs_on_it() {
    let root = wat::parse_str(root()).unwrap();
    let mut app = host()
        .load_bytes_with_libraries(&linked_app(), |named| {
            assert_eq!(named, be_wasm_dylink::identity(&root));
            Ok(root.clone())
        })
        .unwrap();
    app.start().unwrap();
    app.step().unwrap();

    assert_eq!(app.take_outbound(), vec![vec![42 + 5]]);
}
