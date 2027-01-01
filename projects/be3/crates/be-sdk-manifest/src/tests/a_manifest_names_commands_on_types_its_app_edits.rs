use super::*;

#[test]
fn a_manifest_names_commands_on_types_its_app_edits() {
    let document = r#"{
        "id": "be3.map",
        "name": "Map",
        "version": "0.1.0",
        "editors": {
            "map": {
                "id": "378d6c68-d52a-4781-addb-fde9a8aff2e3",
                "edits": "636f756e-7465-722d-626c-6f636b2d0009",
                "display_name": "Map",
                "icon": "x",
                "views": ["Main"]
            }
        },
        "block_types": {
            "map": {
                "id": "636f756e-7465-722d-626c-6f636b2d0009",
                "display_name": "Map",
                "icon": "x",
                "color": [1, 2, 3],
                "module": "map_types.wasm"
            }
        },
        "entry_point": "map.wasm",
        "commands": COMMANDS
    }"#;
    let read = |module: &str, on: &str| {
        let commands = format!(r#"{{"module": "{module}", "on": {on}, "help": "A map"}}"#);
        manifest_from_json(&document.replace("COMMANDS", &commands))
    };

    let manifest = read("map_commands.wasm", r#"["map"]"#).unwrap();
    let map = uuid::uuid!("636f756e-7465-722d-626c-6f636b2d0009");
    let (commands, editor) = manifest.commands_on(map).unwrap();
    assert_eq!(commands.module, "map_commands.wasm");
    assert_eq!(editor, uuid::uuid!("378d6c68-d52a-4781-addb-fde9a8aff2e3"));
    assert_eq!(manifest.commands_on(editor), None);
    for (module, on) in [
        ("../map_commands.wasm", r#"["map"]"#),
        ("map.wasm", r#"["map"]"#),
        ("map_types.wasm", r#"["map"]"#),
        ("map_commands.wasm", "[]"),
        ("map_commands.wasm", r#"["text"]"#),
    ] {
        assert_eq!(
            read(module, on),
            Err(ManifestError::InvalidCommands),
            "{module} on {on}"
        );
    }
}
