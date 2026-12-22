use super::*;

/// The remaps are unread until the input settings are, and until the remapper block they name
/// is loaded; then they run what it names, read again as it changes, if the app it names edits
/// remappers; and nothing once the settings name no remapper.
#[test]
fn the_remapper_block_the_input_settings_name_is_read_and_read_again_as_it_changes() {
    let _installed = be_host_staged::discovery::install_for_testing(&[(
        "settings.json",
        r#"{"id": "be3.settings", "name": "Settings", "version": "0.1.0",
            "entry_point": "settings.wasm", "editors": {"remaps": {
                "id": "00000000-0000-4000-8000-00000000a001",
                "edits": "696e7075-742d-7265-6d61-702d626c6f31",
                "display_name": "Input Remaps", "icon": "x", "views": ["Main"]}}}"#,
    )]);
    let mut remap = Remap::default();
    let mut blocks = Blocks::default();
    let nothing = be_host_stack::Changes::default();
    let block = Uuid::new_v4();

    remap.step(None, &nothing, &mut blocks);
    assert!(!remap.read(), "unread until the input settings are");

    remap.step(Some(Some(block)), &nothing, &mut blocks);
    assert!(!remap.read(), "unread until the block is loaded");

    blocks.remapper(block, "be3.settings", "remap.wasm", b"first");
    remap.step(Some(Some(block)), &changed(block), &mut blocks);
    assert!(remap.read());
    assert_eq!(
        remap.run(),
        Some(&run("be3.settings", "remap.wasm", b"first"))
    );

    blocks.remapper(block, "be3.settings", "remap.wasm", b"second");
    remap.step(Some(Some(block)), &nothing, &mut blocks);
    assert_eq!(
        remap.run(),
        Some(&run("be3.settings", "remap.wasm", b"first")),
        "not read again until the stack says it changed"
    );
    remap.step(Some(Some(block)), &changed(block), &mut blocks);
    assert_eq!(
        remap.run(),
        Some(&run("be3.settings", "remap.wasm", b"second"))
    );

    blocks.remapper(block, "be3.other", "remap.wasm", b"second");
    remap.step(Some(Some(block)), &changed(block), &mut blocks);
    assert!(remap.read());
    assert_eq!(
        remap.run(),
        None,
        "no app but one that edits remappers runs"
    );

    remap.step(Some(None), &nothing, &mut blocks);
    assert!(remap.read());
    assert_eq!(remap.run(), None, "no remapper named runs nothing");
}
