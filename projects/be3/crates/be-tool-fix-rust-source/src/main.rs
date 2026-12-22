use be_tool_fix_rust_source::{fix_interfaces, fix_locks, fix_repository};
use std::env;
use std::error::Error;
use std::path::PathBuf;

/// `[--check] [--interfaces | --locks] [ROOT]`: the fixes of the Rust files under ROOT (`.` by
/// default), or with `--interfaces` ROOT's projects/be3/interfaces.lock alone, from every crate's
/// interfaces, or with `--locks` that and every be3 crate's schema.lock; with `--check`, failing
/// if anything needs fixing rather than fixing it.
fn main() -> Result<(), Box<dyn Error>> {
    let (mut check, mut interfaces, mut locks) = (false, false, false);
    let mut root = PathBuf::from(".");
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "--check" => check = true,
            "--interfaces" => interfaces = true,
            "--locks" => locks = true,
            argument if !argument.starts_with('-') => root = argument.into(),
            argument => return Err(format!("unknown argument: {argument}").into()),
        }
    }
    match (interfaces, locks) {
        (_, true) => fix_locks(&root, check),
        (true, false) => fix_interfaces(&root, check),
        (false, false) => fix_repository(&root, check),
    }
}
