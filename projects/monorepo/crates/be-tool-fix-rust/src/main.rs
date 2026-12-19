use be_tool_fix_rust::{NoRules, fix_repository};
use std::env;
use std::error::Error;
use std::path::PathBuf;

/// `[--check] [ROOT]`: the fixes of the Rust files under ROOT (`.` by default), for a project
/// with no rules of its own; with `--check`, failing if anything needs fixing rather than
/// fixing it.
fn main() -> Result<(), Box<dyn Error>> {
    let (mut check, mut root) = (false, PathBuf::from("."));
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "--check" => check = true,
            argument if !argument.starts_with('-') => root = argument.into(),
            argument => return Err(format!("unknown argument: {argument}").into()),
        }
    }
    fix_repository(&root, check, &NoRules)
}
