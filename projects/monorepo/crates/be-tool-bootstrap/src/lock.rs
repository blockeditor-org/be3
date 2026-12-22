//! The lock step: Cargo.lock brought up to date with the Cargo.toml files, as
//! the cargo a developer runs would, and every crate it names pinned in
//! third-party/rust/downloads.bzl, which buckify's action (projects/monorepo/buck/rust/buckify.bzl)
//! hands cargo on a worker that has no network. ./scripts/verify and
//! ./scripts/ci run it before their buck2 command when [`STAMP`] is not the hash
//! of what the step reads ([`inputs`]), and ./scripts/buckify before it
//! generates; under `--check` it fails instead. It needs the network, and cargo
//! (cargo.rs).

use std::path::Path;
use std::process::{Command, ExitCode};

use be_lib_sha256::{Digest as _, Sha256};

use crate::platform::triple;
use crate::{Result, cargo, deps, repository, write_if_changed};

/// What the step last left in step: the hash of [`inputs`] it wrote.
pub const STAMP: &str = "projects/monorepo/buck/rust/lock.sha256";

const DOWNLOADS: &str = be_lib_crate_pins::DOWNLOADS_PATH;

const MEMBERS: &str = be_lib_crate_pins::MEMBERS_PATH;

/// The environment variable under which the bootstrap is cargo's rustc. cargo
/// asks rustc only for its version and host to resolve a lockfile (rust-version
/// aware resolution), so the step downloads no compiler.
pub const RUSTC_RELEASE: &str = "BE3_LOCK_RUSTC_RELEASE";

const USAGE: &str = "Usage: bootstrap lock [--check]";

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let check = match arguments.as_slice() {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err(USAGE.to_owned()),
    };
    ensure(check)?;
    Ok(ExitCode::SUCCESS)
}

pub fn ensure(check: bool) -> Result<()> {
    let version = cargo::version()?;
    let repository = repository();
    if in_step(repository, &version)? {
        return Ok(());
    }
    if check {
        return Err(format!(
            "Out of date: Cargo.lock or {DOWNLOADS}, with the Cargo.toml files ({STAMP} \
             is not the hash of them). Run ./scripts/verify without --check, which brings them up to date."
        ));
    }
    eprintln!(
        "Cargo.lock and {DOWNLOADS} may be out of date with the Cargo.toml files ({STAMP}): \
         bringing them up to date with cargo {version}."
    );
    let cargo = cargo::ensure()?;
    update(repository, &cargo, &version)?;
    pin(repository)?;
    let stamp = format!(
        "# The SHA-256 of the Cargo.toml files, Cargo.lock, third-party/rust/downloads.bzl and\n\
         # the cargo that last brought them into step (projects/monorepo/crates/be-tool-bootstrap/src/lock.rs).\n\
         # ./scripts/verify brings them up to date again when it differs.\n{}\n",
        inputs(repository, &version)?
    );
    write_if_changed(&repository.join(STAMP), stamp.as_bytes())?;
    Ok(())
}

/// Whether nothing the step reads changed since it last ran.
pub fn in_step(repository: &Path, version: &str) -> Result<bool> {
    let recorded = std::fs::read_to_string(repository.join(STAMP)).unwrap_or_default();
    Ok(recorded_hash(&recorded) == Some(inputs(repository, version)?.as_str()))
}

/// Says, after a build that failed, that the manifests changed since ./scripts/buckify: buck2
/// builds from the facts it wrote, to which a dependency added since is an unresolved crate.
pub fn explain_failure() {
    let in_step = cargo::version().and_then(|version| in_step(repository(), &version));
    if in_step == Ok(false) {
        eprintln!(
            "\nA Cargo.toml or Cargo.lock changed since ./scripts/buckify last ran, and buck2 does not \
             see a dependency added since (\"unlinked crate\"): run ./scripts/buckify, then try again."
        );
    }
}

/// Every workspace member with a Cargo.toml, sorted, as the root Cargo.toml's members name them
/// (be_lib_crate_pins::workspace_members).
fn members(repository: &Path) -> Result<Vec<String>> {
    Ok(be_lib_crate_pins::workspace_members(repository)
        .into_iter()
        .filter(|member| repository.join(member).join("Cargo.toml").is_file())
        .collect())
}

/// Fails unless the members index names every workspace member and nothing
/// else. Only ./scripts/buckify can plan a crate it does not name yet, since
/// only BXL can find one (projects/monorepo/buck/rust/buckify.bxl), and a crate without its
/// generated facts (the PACKAGE beside its Cargo.toml) has no targets.
pub fn check_members() -> Result<()> {
    let repository = repository();
    let named = be_lib_crate_pins::members(&read(repository, MEMBERS)?);
    let members = members(repository)?;
    let new: Vec<&str> = members
        .iter()
        .map(String::as_str)
        .filter(|member| !named.iter().any(|name| name == member))
        .collect();
    let gone: Vec<&str> = named
        .iter()
        .map(String::as_str)
        .filter(|name| !members.iter().any(|member| member == name))
        .collect();
    if new.is_empty() && gone.is_empty() {
        return Ok(());
    }
    let list = |label: &str, paths: &[&str]| {
        if paths.is_empty() {
            String::new()
        } else {
            format!(" {label} {}.", paths.join(", "))
        }
    };
    Err(format!(
        "{MEMBERS} does not name the workspace's crates:{}{} Run ./scripts/buckify, which plans them anew.",
        list("It lacks", &new),
        list("It names, with no Cargo.toml,", &gone),
    ))
}

fn recorded_hash(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
}

/// The hash of everything the step reads: the root Cargo.toml and each
/// workspace member's Cargo.toml, Cargo.lock, the
/// downloads and cargo's release, with paths written with / and lines ended
/// with \n, so a checkout on Windows hashes the same.
pub fn inputs(repository: &Path, version: &str) -> Result<String> {
    let mut files = vec!["Cargo.toml".to_owned(), "Cargo.lock".to_owned()];
    let mut manifests: Vec<String> = members(repository)?
        .iter()
        .map(|member| format!("{member}/Cargo.toml"))
        .collect();
    manifests.sort();
    files.extend(manifests);
    let mut hasher = Sha256::new();
    hasher.update(format!("cargo {version}\n"));
    let mut add = |name: &str, text: &str| {
        let text = text.replace("\r\n", "\n");
        hasher.update(format!("{name}\n{}\n", text.len()));
        hasher.update(text);
    };
    for file in &files {
        add(file, &read(repository, file)?);
    }
    add("downloads", &read(repository, DOWNLOADS)?);
    Ok(be_lib_sha256::finish(hasher))
}

fn read(repository: &Path, file: &str) -> Result<String> {
    std::fs::read_to_string(repository.join(file))
        .map_err(|error| format!("could not read {file}: {error}"))
}

/// `cargo update --workspace`: what any cargo command does to a lockfile out of
/// date with the manifests, changing no crate it does not have to. cargo's home
/// is the step's own, so a developer's cargo configuration plays no part.
fn update(repository: &Path, cargo: &Path, version: &str) -> Result<()> {
    let status = cargo_command(repository, cargo, version)?
        .args(["update", "--workspace"])
        .status()
        .map_err(|error| format!("could not run {}: {error}", cargo.display()))?;
    if !status.success() {
        return Err("cargo could not bring Cargo.lock up to date with the Cargo.toml files; it says why above.".to_owned());
    }
    Ok(())
}

/// The pinned cargo, run in the checkout with the step's own home, the bootstrap as its rustc
/// and no wrapper.
pub fn cargo_command(repository: &Path, cargo: &Path, version: &str) -> Result<Command> {
    let rustc = std::env::current_exe()
        .map_err(|error| format!("could not find the bootstrap's own path: {error}"))?;
    let tools = repository.join("target/tools");
    let mut command = Command::new(cargo);
    command
        .current_dir(repository)
        .env("CARGO_HOME", tools.join("cargo-home"))
        .env("CARGO_TARGET_DIR", tools.join("cargo-target"))
        .env("RUSTC", rustc)
        .env(RUSTC_RELEASE, version)
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTC_WORKSPACE_WRAPPER");
    Ok(command)
}

/// Rewrites the downloads from Cargo.lock: a crate already pinned keeps
/// its size, and a new one is downloaded from crates.io, checked against the
/// checksum Cargo.lock has for it, and pinned with its size.
fn pin(repository: &Path) -> Result<()> {
    let locked = be_lib_crate_pins::locked(&read(repository, "Cargo.lock")?);
    let mut sizes = be_lib_crate_pins::pinned_sizes(&read(repository, DOWNLOADS)?);
    let mut new = Vec::new();
    for (key, crate_) in &locked {
        if sizes.contains_key(key) {
            continue;
        }
        let archive = deps::fetch(&crate_.sha256, &[crate_.url()], true)?;
        let size = std::fs::metadata(&archive)
            .map_err(|error| format!("could not read {}: {error}", archive.display()))?
            .len();
        eprintln!("Pinned {key}, {size} bytes.");
        sizes.insert(key.clone(), size);
        new.push((format!("crate {key}"), crate_.sha256.clone(), archive));
    }
    // Each new crate goes to our CDN, which buck2 downloads it from, before the downloads name it
    // (projects/monorepo/crates/be-lib-deps).
    let files: Vec<be_lib_deps::Local> = new
        .iter()
        .map(|(what, sha256, path)| be_lib_deps::Local { what, sha256, path })
        .collect();
    be_lib_deps::CDN.upload(repository, &files)?;
    for (_, _, path) in &new {
        let _ = std::fs::remove_file(path);
    }
    let updated = be_lib_crate_pins::render(&locked, &sizes)?;
    if write_if_changed(&repository.join(DOWNLOADS), updated.as_bytes())? {
        eprintln!("Updated {DOWNLOADS}.");
    }
    Ok(())
}

/// The bootstrap as cargo's rustc (`RUSTC_RELEASE`): `rustc -vV` answered
/// with the pinned release and this machine's triple, and nothing else.
pub fn rustc(release: &str, arguments: &[String]) -> ExitCode {
    if arguments != ["-vV"] {
        eprintln!(
            "The lock step's cargo asked rustc for more than its version ({}), which it cannot answer.",
            arguments.join(" ")
        );
        return ExitCode::FAILURE;
    }
    println!(
        "rustc {release}\nbinary: rustc\nhost: {}\nrelease: {release}",
        triple()
    );
    ExitCode::SUCCESS
}
