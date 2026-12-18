//! ./scripts/buckify: the crates' facts (each crate's PACKAGE, the members
//! index and third-party/rust/crates.bzl) and Cargo.lock brought up to date
//! with the Cargo.toml files, as ./scripts/verify does, so that a manifest
//! change builds before then. The lock step first (lock.rs), with the network,
//! then one buck2 command, projects/monorepo/buck/rust/buckify.bxl, which generates the facts
//! on a worker from cargo's own plans, and then the bootstrap writes them into
//! the checkout (be_lib_crate_pins::generated). With --check nothing is
//! written, and it fails if anything is out of date.
//!
//! Nothing it runs is built from the facts it brings up to date except
//! projects/monorepo/crates/be-tool-buck, which plans them: when the checked-in facts cannot
//! build it, because its own dependencies changed, it runs once more with
//! be-tool-buck built by cargo inside the action (projects/monorepo/buck/rust/buckify.bzl), so
//! that buckify always recovers in one run.

use std::path::Path;
use std::process::ExitCode;

use crate::{Result, buck, deps, lock, repository};

const USAGE: &str = "Usage: ./scripts/buckify [--check]";

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let check = match arguments.as_slice() {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err(USAGE.to_owned()),
    };
    lock::ensure(check)?;
    deps::ensure(check)?;
    let buck2 = buck::prepare()?;
    buck::write_build_id()?;
    let members = be_lib_crate_pins::workspace_members(repository()).join(",");
    let bxl = |cargo_built: bool| -> Result<(i32, Vec<u8>)> {
        let mut arguments: Vec<String> = [
            "bxl",
            "root//projects/monorepo/buck/rust/buckify.bxl:main",
            "--",
            "--members",
            &members,
        ]
        .map(str::to_owned)
        .to_vec();
        if cargo_built {
            arguments.extend(["--cargo_built".to_owned(), "true".to_owned()]);
        }
        buck::retrying(&buck2, &arguments, false, true, None)
    };
    let (mut status, mut output) = bxl(false)?;
    if status != 0 {
        eprintln!(
            "buckify could not plan with projects/monorepo/crates/be-tool-buck built from the checked-in facts; \
             planning again with it built by cargo."
        );
        (status, output) = bxl(true)?;
    }
    if status != 0 {
        return Ok(buck::exit_code(status));
    }
    let output = String::from_utf8_lossy(&output);
    let generated = output
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(kind, _)| *kind == "generated")
        .map(|(_, path)| path.trim_end_matches('\r').to_owned())
        .ok_or("projects/monorepo/buck/rust/buckify.bxl did not print its generated line.")?;
    let written = be_lib_crate_pins::generated::write(
        Path::new(&generated),
        repository(),
        check,
        "./scripts/buckify",
    );
    if written.failed {
        if check {
            println!(
                "Out of date with the Cargo.toml files; run ./scripts/buckify without --check."
            );
        }
        return Ok(ExitCode::FAILURE);
    }
    if !written.stale {
        println!("The crates' facts and Cargo.lock were up to date.");
    }
    Ok(ExitCode::SUCCESS)
}
