use super::*;

/// A manifest whose app stages one block type, named `name`.
fn manifest(name: &str) -> String {
    format!(
        r#"{{"id": "be3.{name}", "name": "{name}", "version": "0.1.0", "entry_point": "{name}.wasm",
            "block_types": {{"{name}": {{"id": "6f4d8f85-7991-4cdf-ae41-b52630df014b",
                "display_name": "{name}", "icon": "", "color": [0, 0, 0],
                "module": "{name}_types.wasm"}}}}}}"#
    )
}

/// The catalog of the apps staged is read again only once they are others than it was read
/// from: the same apps, as discovery hands them, are no change, and apps staged anew are, even
/// the same ones.
#[test]
fn the_apps_staged_are_read_again_only_once_they_are_others() {
    let mut read = ReadFrom::default();
    let text = manifest("text");
    let installed = be_host_staged::discovery::install_for_testing(&[("text.json", &text)]);
    assert!(
        read.changed(&be_host_staged::discovery::apps()),
        "the first read is made"
    );
    assert!(
        !read.changed(&be_host_staged::discovery::apps()),
        "and the same apps ask for none again"
    );
    drop(installed);

    let _installed = be_host_staged::discovery::install_for_testing(&[("text.json", &text)]);
    assert!(
        read.changed(&be_host_staged::discovery::apps()),
        "apps staged anew are read again"
    );
}
