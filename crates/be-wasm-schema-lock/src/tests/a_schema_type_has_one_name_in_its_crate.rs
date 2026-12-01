use super::*;

#[test]
fn a_schema_type_has_one_name_in_its_crate() {
    one_error(
        lock_of(&[("a.rs", PERSON), ("b.rs", PERSON)], &Lock::default()),
        "in both a.rs and b.rs",
    );
    // Also in modules of one file, as the lockfile and frozen records key types by name.
    let modules = format!("mod one {{ {PERSON} }} mod two {{ {PERSON} }}");
    one_error(
        lock_of(&[("a.rs", &modules)], &Lock::default()),
        "twice in a.rs",
    );
}
