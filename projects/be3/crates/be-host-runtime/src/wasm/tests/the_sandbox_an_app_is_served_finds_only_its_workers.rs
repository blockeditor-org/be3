/// The sandbox an app is served finds only its workers, under workers/<id>/: never the app itself.
#[test]
fn the_sandbox_an_app_is_served_finds_only_its_workers() {
    let _installed = be_host_staged::discovery::install_for_testing(&[(
        "be3.map.app.json",
        r#"{"id": "be3.map", "name": "Map", "version": "0.1.0", "entry_point": "map.wasm",
            "workers": ["tiles.wasm"], "editors": {"map": {
                "id": "00000000-0000-4000-8000-00000000a001",
                "display_name": "Map", "icon": "x", "views": ["Main"]}}}"#,
    )]);
    assert_eq!(
        crate::wasm::staged_worker("be3.map", "tiles.wasm").map(|staged| staged.entry().to_owned()),
        Ok("workers/be3.map/tiles.wasm".to_owned())
    );
    assert!(
        crate::wasm::staged_worker("be3.map", "map.wasm").is_err(),
        "an app starts its workers, never itself"
    );
}
