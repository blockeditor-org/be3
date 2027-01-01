use crate::stage::layout;

/// An app's commands are staged under the name its manifest gives them, with its module or without
/// it, and ones it does not name are refused.
#[test]
fn stage_puts_an_apps_commands_beside_it() {
    let directory = std::env::temp_dir().join(format!("stage-commands-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let manifest = directory.join("manifest.json");
    std::fs::write(
        &manifest,
        r#"{"id": "be3.map", "entry_point": "map.wasm", "commands": {"module": "map_commands.wasm"}}"#,
    )
    .unwrap();
    let commands = directory.join("map_commands.wasm");
    std::fs::write(&commands, b"\0asm\x01\0\0\0").unwrap();
    let app = format!("{}=", manifest.display());
    let staged = layout(&[app.clone(), format!("--commands={}", commands.display())]).unwrap();
    assert!(
        staged.contains_key("map_commands.wasm"),
        "{:?}",
        staged.keys()
    );

    let error = layout(&[app, "--commands=out/other.wasm".to_owned()]).unwrap_err();
    assert!(
        error.contains("names map_commands.wasm as its commands"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(directory);
}
