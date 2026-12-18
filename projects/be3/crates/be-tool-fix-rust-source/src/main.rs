use be_tool_fix_rust_source::{fix_interfaces, fix_repository};
use std::env;
use std::error::Error;
use std::path::PathBuf;

/// `[--check] [--interfaces] [ROOT]`: the fixes of the Rust files under ROOT (`.` by default), or
/// with `--interfaces` ROOT's projects/be3/interfaces.lock alone, from every crate's interfaces;
/// with `--check`, failing if anything needs fixing rather than fixing it.
fn main() -> Result<(), Box<dyn Error>> {
    let (mut check, mut interfaces, mut root) = (false, false, PathBuf::from("."));
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "--check" => check = true,
            "--interfaces" => interfaces = true,
            argument if !argument.starts_with('-') => root = argument.into(),
            argument => return Err(format!("unknown argument: {argument}").into()),
        }
    }
    match interfaces {
        true => fix_interfaces(&root, check),
        false => fix_repository(&root, check),
    }
}
