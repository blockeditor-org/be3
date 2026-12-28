use super::*;

#[test]
fn a_long_name_is_cut_and_keeps_its_extension() {
    let long = "é".repeat(300);
    let named = export_name(&long, "rs");
    assert!(named.len() <= 200 && named.ends_with("é.rs"), "{named}");
    assert_eq!(export_name(&format!("{long}.rs"), "rs"), named);
    assert!(export_name("a", &long).len() <= 200);
}
