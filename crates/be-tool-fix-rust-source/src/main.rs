use be_tool_fix_rust_source::{fix_interfaces, fix_repository};
use std::env;
use std::error::Error;
use std::path::Path;

/// `[--check] [--interfaces]`: the fixes of the crates under `.`, or with `--interfaces`
/// `./interfaces.lock` alone, from every crate's interfaces; with `--check`, failing if
/// anything needs fixing rather than fixing it.
fn main() -> Result<(), Box<dyn Error>> {
    let (mut check, mut interfaces) = (false, false);
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "--check" => check = true,
            "--interfaces" => interfaces = true,
            argument => return Err(format!("unknown argument: {argument}").into()),
        }
    }
    match interfaces {
        true => fix_interfaces(Path::new("."), check),
        false => fix_repository(Path::new("."), check),
    }
}
