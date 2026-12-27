use std::io::Write as _;

use super::*;

/// An APK, which is a zip, or a folder.
#[test]
fn a_module_is_found_by_its_hash_in_a_build_named() {
    let name = "a_module_is_found_by_its_hash_in_a_build_named";
    let directory = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let folder = directory.join("folder/within");
    std::fs::create_dir_all(&folder).expect("a directory");
    std::fs::write(folder.join("text.wasm"), b"in a folder").expect("a module");
    let apk = directory.join("be-host.apk");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&apk).expect("a file"));
    for (name, holds) in [
        ("lib/be-host.so", "no module"),
        ("assets/text.wasm", "in an APK"),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("a file begins");
        zip.write_all(holds.as_bytes()).expect("it is written");
    }
    zip.finish().expect("the zip ends");

    let modules = Modules::of("", vec![apk, directory.join("folder")]);
    for module in ["in a folder", "in an APK"] {
        let found = modules.find(&be_wasm_dylink::identity(module.as_bytes()));
        assert_eq!(found.as_deref(), Ok(module.as_bytes()));
    }
    let _ = std::fs::remove_dir_all(&directory);
}
