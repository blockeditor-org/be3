use be_sdk_manifest::staged::{StagedApp, read_index};

use crate::stage::{Entry, layout};

#[test]
fn stage_names_libraries_by_their_sha256_and_apps_by_their_id() {
    let directory = std::env::temp_dir().join(format!("stage-names-{}", std::process::id()));
    std::fs::create_dir_all(directory.join("data/files")).unwrap();
    let path = |name: &str| directory.join(name).to_string_lossy().into_owned();
    std::fs::write(path("library.wasm"), "abc").unwrap();
    let manifest = r#"{"id": "be3.notes", "block_types": {"note": {"module": "notes_types.wasm"}}, "entry_point": "notes.wasm"}"#;
    std::fs::write(path("manifest.json"), manifest).unwrap();
    // A module that imports the function env.draw.
    let module = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x02\x0c\x01\x03env\x04draw\0\0";
    std::fs::write(path("notes.wasm"), module).unwrap();
    for name in ["notes_types.wasm", "data/files/a.txt"] {
        std::fs::write(path(name), name).unwrap();
    }
    // The root, no app, which imports the function env.fill.
    let root = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x02\x0c\x01\x03env\x04fill\0\0";
    std::fs::write(path("root.wasm"), root).unwrap();
    let staged = layout(&[
        format!("--library={}", path("library.wasm")),
        format!("{}={}", path("manifest.json"), path("notes.wasm")),
        format!("--data={}", path("data")),
        format!("--app-type={}", path("notes_types.wasm")),
        "--index".into(),
        format!("--module={}", path("root.wasm")),
    ])
    .unwrap();
    assert_eq!(
        staged.keys().collect::<Vec<_>>(),
        [
            "apps.json",
            "data/be3.notes/files/a.txt",
            "lib-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.wasm",
            "library-imports.txt",
            "notes.wasm",
            "notes_types.wasm",
            "root.wasm",
        ]
    );
    let Entry::Write(index) = &staged["apps.json"] else {
        panic!("the stage writes the index itself");
    };
    assert_eq!(
        read_index(index).unwrap(),
        [StagedApp {
            id: "be3.notes".to_owned(),
            manifest: manifest.to_owned(),
            type_module_tag: Some(be_wasm_dylink::sha256(b"notes_types.wasm")),
        }]
    );
    assert_eq!(
        staged["library-imports.txt"],
        Entry::Write(b"draw\nfill\n".to_vec())
    );
    let input = |argument, part, within: &str| Entry::Input {
        argument,
        part,
        within: within.into(),
    };
    assert_eq!(staged["notes.wasm"], input(1, 1, ""));
    assert_eq!(
        staged["data/be3.notes/files/a.txt"],
        input(2, 0, "files/a.txt")
    );
    let _ = std::fs::remove_dir_all(directory);
}
