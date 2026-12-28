use crate::plain::export_name;

#[test]
fn an_exported_files_name_holds_no_path() {
    assert_eq!(export_name("a/b", "rs"), "a-b.rs");
    assert_eq!(export_name("a.b/c", "b/c"), "a.b-c");
    assert_eq!(export_name("", "/../x"), "Untitled.-..-x");
}
