use super::*;
use crate::fix_locks;
use std::fs;

fn point(marker: &str, fields: &str) -> String {
    format!("#[derive(Schema)]\n#[schema({marker})]\npub struct Point {{\n{fields}}}\n")
}

#[test]
fn fix_locks_refuses_what_a_frozen_type_cannot_take() {
    let root = temporary_directory();
    let source = root.join("projects/be3/crates/widget/src");
    fs::create_dir_all(&source).unwrap();
    let lock = root.join("projects/be3/crates/widget/schema.lock");
    let both = "    pub x: i32,\n    pub y: i32,\n";
    fs::write(source.join("lib.rs"), point("unfrozen", both)).unwrap();

    fix_locks(&root).unwrap();
    let written = fs::read_to_string(&lock).unwrap();
    assert!(
        written.contains("struct Point\n  1 x\n  2 y\n"),
        "{written}"
    );

    // Freezing it, then removing a field without retiring it, is refused.
    fs::write(source.join("lib.rs"), point("frozen", both)).unwrap();
    fix_locks(&root).unwrap();
    assert!(
        fs::read_to_string(&lock)
            .unwrap()
            .contains("struct Point\n  frozen from 3\n")
    );
    // A frozen record of no frozen type is refused.
    let frozen = root.join("projects/be3/crates/widget/schema.frozen");
    fs::write(&frozen, "frozen widget::Line\n  golden 00\n").unwrap();
    let orphaned = fix_locks(&root).unwrap_err().to_string();
    assert!(
        orphaned.contains("a record of widget::Line, which is no frozen type of the crate"),
        "{orphaned}"
    );
    fs::write(&frozen, "frozen widget::Point\n  golden 00\n").unwrap();
    fix_locks(&root).unwrap();
    // So is a record of a type whose lockfile no longer says from which id on it is frozen.
    let locked = fs::read_to_string(&lock).unwrap();
    fs::write(&lock, locked.replace("  frozen from 3\n", "")).unwrap();
    let lost = fix_locks(&root).unwrap_err().to_string();
    assert!(lost.contains("has lost its `frozen from` line"), "{lost}");
    fs::write(&lock, locked).unwrap();
    fs::remove_file(&frozen).unwrap();
    fs::write(source.join("lib.rs"), point("frozen", "    pub x: i32,\n")).unwrap();
    let refused = fix_locks(&root).unwrap_err().to_string();
    assert!(
        refused.contains("Point.y is frozen and no longer in the source"),
        "{refused}"
    );

    // A crate whose Schema types are all gone loses its lockfile, unless one was frozen.
    fs::write(source.join("lib.rs"), "pub fn nothing() {}\n").unwrap();
    assert!(fix_locks(&root).is_err());
    fs::write(
        &lock,
        fs::read_to_string(&lock)
            .unwrap()
            .replace("  frozen from 3\n", ""),
    )
    .unwrap();
    fix_locks(&root).unwrap();
    assert!(!lock.exists());

    // A document's model is a Schema type.
    fs::write(
        source.join("lib.rs"),
        "#[derive(Model)]\n#[schema(unfrozen)]\npub struct Note {\n    pub text: String,\n}\n",
    )
    .unwrap();
    fix_locks(&root).unwrap();
    let written = fs::read_to_string(&lock).unwrap();
    assert!(written.contains("struct Note\n  1 text\n"), "{written}");

    fs::remove_dir_all(root).unwrap();
}
