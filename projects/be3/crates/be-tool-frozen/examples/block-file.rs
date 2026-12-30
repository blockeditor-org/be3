use std::path::PathBuf;

fn main() -> Result<(), String> {
    let Some(file) = std::env::args().nth(1) else {
        return Err(
            "usage: block-file FILE, such as projects/be3/crates/be-tool-frozen/src/fixtures/2026_12_30.block"
                .to_owned(),
        );
    };
    let file = PathBuf::from(file);
    if file.exists() {
        return Err(format!(
            "{} already exists, and a fixture is never replaced",
            file.display()
        ));
    }
    be_lib_build_id::install("block-file");
    let bytes = tokio::runtime::Runtime::new()
        .map_err(|error| error.to_string())?
        .block_on(be_tool_frozen::block_file::block_file())?;
    std::fs::write(&file, bytes).map_err(|error| error.to_string())?;
    println!("wrote {}", file.display());
    Ok(())
}
