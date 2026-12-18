use std::path::PathBuf;
use std::process::{Command, ExitCode};

use crate::download::{is_executable, make_executable};
use crate::platform::{EXE, triple};
use crate::{Result, deps, partial_path, repository};

/// Where the buck2 third-party/dependencies.json declares is installed.
pub fn path() -> Result<PathBuf> {
    let version = deps::version("buck2")?;
    Ok(repository().join(format!("target/tools/buck2-{version}/buck2{EXE}")))
}

pub fn install_command(arguments: Vec<String>) -> Result<ExitCode> {
    if !arguments.is_empty() {
        return Err("Usage: install-buck2".to_owned());
    }
    let destination = path()?;
    if is_executable(&destination) {
        println!(
            "buck2 {} is already installed at {}",
            deps::version("buck2")?,
            destination.display()
        );
        return Ok(ExitCode::SUCCESS);
    }
    install()?;
    Ok(ExitCode::SUCCESS)
}

pub fn ensure() -> Result<PathBuf> {
    let destination = path()?;
    if !is_executable(&destination) {
        install()?;
    }
    Ok(destination)
}

fn install() -> Result<()> {
    let version = deps::version("buck2")?;
    let release = format!("buck2-{}{EXE}.zst", triple());
    let (sources, sha256, _) = deps::locked("buck2", &release)?;
    let destination = path()?;
    let directory = destination.parent().unwrap_or(repository()).to_path_buf();

    eprintln!("Downloading buck2 {version}...");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
    let archive = deps::fetch(&sha256, &sources, false)?;
    let compressed = std::fs::read(&archive)
        .map_err(|error| format!("could not read {}: {error}", archive.display()))?;
    let binary = zstd::decode_all(compressed.as_slice())
        .map_err(|error| format!("could not decompress {release}: {error}"))?;
    let partial = partial_path(&destination);
    std::fs::write(&partial, binary)
        .map_err(|error| format!("could not write {}: {error}", partial.display()))?;
    make_executable(&partial)?;
    std::fs::rename(&partial, &destination)
        .map_err(|error| format!("could not write {}: {error}", destination.display()))?;
    let _ = std::fs::remove_file(&archive);

    let installed = Command::new(&destination)
        .arg("--version")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default();
    eprintln!("Installed {installed} at {}", destination.display());
    Ok(())
}
