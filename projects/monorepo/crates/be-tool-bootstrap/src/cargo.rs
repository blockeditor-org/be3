//! The cargo the lock step runs (lock.rs): rust-toolchain.toml's release, Rust's
//! own build for this machine, as third-party/dependencies.json declares it,
//! unpacked into target/tools/cargo-<version>/.

use std::path::PathBuf;

use crate::download::{is_executable, make_executable};
use crate::platform::{EXE, triple};
use crate::{Result, deps, partial_path, repository};

/// The cargo release pinned (third-party/dependencies.json's cargo, which is rust-toolchain.toml's
/// channel: ./scripts/verify checks that).
pub fn version() -> Result<String> {
    deps::version("cargo")
}

pub fn ensure() -> Result<PathBuf> {
    let version = version()?;
    let destination = repository().join(format!("target/tools/cargo-{version}/cargo{EXE}"));
    if is_executable(&destination) {
        return Ok(destination);
    }
    let triple = triple();
    let (sources, sha256, _) = deps::locked("cargo", &format!("{triple}.tar.gz"))?;
    let release = format!("cargo-{version}-{triple}");
    let directory = destination.parent().unwrap_or(repository()).to_path_buf();
    eprintln!("Downloading cargo {version}...");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
    let archive = deps::fetch(&sha256, &sources, false)?;
    let file = std::fs::File::open(&archive)
        .map_err(|error| format!("could not read {}: {error}", archive.display()))?;
    let inside = format!("{release}/cargo/bin/cargo{EXE}");
    let binary = crate::tar::file(flate2::read::GzDecoder::new(file), &inside)?
        .ok_or_else(|| format!("{release}.tar.gz holds no {inside}"))?;
    let partial = partial_path(&destination);
    std::fs::write(&partial, binary)
        .map_err(|error| format!("could not write {}: {error}", partial.display()))?;
    make_executable(&partial)?;
    std::fs::rename(&partial, &destination)
        .map_err(|error| format!("could not write {}: {error}", destination.display()))?;
    let _ = std::fs::remove_file(&archive);
    eprintln!("Installed cargo {version} at {}", destination.display());
    Ok(destination)
}
