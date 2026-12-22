use super::*;
use crate::fix_locks;
use std::fs;

#[test]
fn fix_locks_writes_the_lockfiles_and_nothing_else() {
    let root = temporary_directory();
    let source = root.join("projects/be3/crates/widget/src");
    let fixture = root.join("projects/be3/compile_fail");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&fixture).unwrap();
    let unformatted = "#[be_wasm_ops::interface(package = \"be3:widget\")]\npub mod turns {\n      #[derive(Schema)]\n    #[schema(unfrozen)]\n    pub struct Turn { pub by: i32 }\n    pub trait Turns {\n        async fn turn(turn: Turn);\n    }\n}\n";
    fs::write(source.join("lib.rs"), unformatted).unwrap();
    fs::write(
        fixture.join("refused.rs"),
        unformatted.replace("be3:widget", "be3:refused"),
    )
    .unwrap();

    let stale = fix_locks(&root, true).unwrap_err().to_string();
    assert!(stale.contains("widget/schema.lock"), "{stale}");
    assert!(stale.contains("projects/be3/interfaces.lock"), "{stale}");
    fix_locks(&root, false).unwrap();
    fix_locks(&root, true).unwrap();
    let schema = fs::read_to_string(root.join("projects/be3/crates/widget/schema.lock")).unwrap();
    assert!(schema.contains("struct Turn\n  1 by\n"), "{schema}");
    let interfaces = fs::read_to_string(root.join("projects/be3/interfaces.lock")).unwrap();
    assert!(interfaces.contains("be3:widget/turns"), "{interfaces}");
    assert!(!interfaces.contains("be3:refused"), "{interfaces}");
    assert_eq!(
        fs::read_to_string(source.join("lib.rs")).unwrap(),
        unformatted,
        "the source is left as it was"
    );

    fs::remove_dir_all(root).unwrap();
}
