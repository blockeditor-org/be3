use std::{fs, path::PathBuf};

use be_tool_frozen::freeze::frozen;

fn main() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let (Some(root), Some(name)) = (arguments.next(), arguments.next()) else {
        return Err("usage: freeze SNAPSHOTS-DIRECTORY NAME, such as 2026_10_16".to_owned());
    };
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return Err(format!(
            "{name:?} is not a snapshot name; use lowercase letters, digits and _, such as 2026_10_12"
        ));
    }
    let root = PathBuf::from(root);
    let archive = root.join(format!("{name}.zip"));
    let module = root.join(format!("s{name}.rs"));
    if archive.exists() || module.exists() {
        return Err(format!(
            "{} already exists, and a snapshot is never replaced",
            archive.display()
        ));
    }
    be_lib_build_id::install("freeze");
    let (snapshot, files) = frozen(&name)?;
    let text = |error: std::io::Error| error.to_string();
    fs::write(&archive, files).map_err(text)?;
    fs::write(
        &module,
        format!(
            "use super::{{Snapshot, Tables, Usage}};\n\npub const SNAPSHOT: Snapshot = {snapshot:#?};\n\npub const FILES: &[u8] = include_bytes!(\"{name}.zip\");\n"
        ),
    )
    .map_err(text)?;
    println!(
        "wrote {} and {}; add `mod s{name};` and `(&s{name}::SNAPSHOT, s{name}::FILES)` to SNAPSHOTS in {}",
        archive.display(),
        module.display(),
        root.with_extension("rs").display()
    );
    Ok(())
}
