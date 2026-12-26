use super::*;

/// The remaps are unread until the input settings are, and until the remapper block they name
/// is loaded; then they run what it names, read again as it changes; and nothing once the
/// settings name no remapper, or it names an app that has no editor for one, which the person is
/// told.
#[test]
fn the_remapper_block_the_input_settings_name_is_read_and_read_again_as_it_changes() {
    let remaps = manifest("remaps", &InputRemapper::CONTENT_TYPE.to_string());
    let notes = manifest("notes", "any");
    let _installed = be_host_staged::install_for_testing(&[("remaps", &remaps), ("notes", &notes)]);
    let mut remap = Remap::default();
    let mut blocks = Blocks::default();
    let nothing = be_host_stack::Changes::default();
    let block = Uuid::new_v4();

    remap.step(None, &nothing, &mut blocks);
    assert!(!remap.read(), "unread until the input settings are");

    remap.step(Some(Some(block)), &nothing, &mut blocks);
    assert!(!remap.read(), "unread until the block is loaded");

    blocks.remapper(block, "be3.remaps", "remap.wasm", b"first");
    remap.step(Some(Some(block)), &changed(block), &mut blocks);
    assert!(remap.read());
    assert_eq!(
        remap.run(),
        Some(&run("be3.remaps", "remap.wasm", b"first"))
    );

    blocks.remapper(block, "be3.remaps", "remap.wasm", b"second");
    remap.step(Some(Some(block)), &nothing, &mut blocks);
    assert_eq!(
        remap.run(),
        Some(&run("be3.remaps", "remap.wasm", b"first")),
        "not read again until the stack says it changed"
    );
    remap.step(Some(Some(block)), &changed(block), &mut blocks);
    assert_eq!(
        remap.run(),
        Some(&run("be3.remaps", "remap.wasm", b"second"))
    );

    blocks.remapper(block, "be3.notes", "remap.wasm", b"");
    remap.step(Some(Some(block)), &changed(block), &mut blocks);
    assert!(remap.read());
    assert_eq!(
        remap.run(),
        None,
        "an app that remaps no input runs nothing"
    );
    let told = be_host_base::notices::shown();
    assert!(
        told.iter()
            .any(|notice| notice.message.contains("be3.notes")),
        "the person is told which app it is: {told:?}"
    );

    remap.step(Some(None), &nothing, &mut blocks);
    assert!(remap.read());
    assert_eq!(remap.run(), None, "no remapper named runs nothing");
}
