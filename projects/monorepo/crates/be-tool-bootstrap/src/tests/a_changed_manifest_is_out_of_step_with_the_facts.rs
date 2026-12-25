use crate::lock::{STAMP, in_step, inputs};

#[test]
fn a_changed_manifest_is_out_of_step_with_the_facts() {
    let root = std::env::temp_dir().join(format!("be3-lock-step-{}", std::process::id()));
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"projects/be3/crates/one\"]\n",
    );
    write("projects/be3/crates/one/Cargo.toml", "[package]\n");
    write("Cargo.lock", "");
    write(be_lib_crate_pins::DOWNLOADS_PATH, "");
    let before = in_step(&root, "1.0.0").unwrap();
    write(STAMP, &inputs(&root, "1.0.0").unwrap());
    let after = in_step(&root, "1.0.0").unwrap();
    write(
        "projects/be3/crates/one/Cargo.toml",
        "[package]\n[dependencies]\n",
    );
    let changed = in_step(&root, "1.0.0").unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!([before, after, changed], [false, true, false]);
}
