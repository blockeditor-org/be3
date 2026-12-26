use std::ffi::OsString;
use std::path::{Path, PathBuf};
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

    let installed = command(&destination)
        .arg("--version")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default();
    eprintln!("Installed {installed} at {}", destination.display());
    Ok(())
}

/// What buck2 is given of this process's environment, on every machine alike: actions and tests
/// that run on this machine see the environment buck2's daemon started with, and what they make
/// may go to every other machine, so nothing that changes it, and no credential, is in here.
const KEPT: &[&str] = &[
    "HOME",
    "LOGNAME",
    "TERM",
    "TMPDIR",
    "USER",
    // How buck2 downloads behind a proxy.
    "ALL_PROXY",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "SSL_CERT_DIR",
    "SSL_CERT_FILE",
    "all_proxy",
    "http_proxy",
    "https_proxy",
    "no_proxy",
];

/// What a program on Windows does not start or find its files without.
const KEPT_ON_WINDOWS: &[&str] = &[
    "APPDATA",
    "COMSPEC",
    "LOCALAPPDATA",
    "PATH",
    "PATHEXT",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "SYSTEMDRIVE",
    "SYSTEMROOT",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "WINDIR",
];

/// The build server's worker's own.
const PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

/// The environment buck2 runs in, given this process's.
pub(crate) fn environment(
    own: impl Iterator<Item = (OsString, OsString)>,
    windows: bool,
) -> Vec<(OsString, OsString)> {
    let kept = |name: &OsString| {
        name.to_str().is_some_and(|name| {
            KEPT.contains(&name)
                || windows && KEPT_ON_WINDOWS.contains(&name.to_uppercase().as_str())
        })
    };
    let mut environment: Vec<_> = own.filter(|(name, _)| kept(name)).collect();
    if !windows {
        environment.push(("PATH".into(), PATH.into()));
    }
    environment
}

/// A command of the buck2 at `path`. Everything that runs it goes through this, as whichever
/// comes first starts the daemon.
pub fn command(path: &Path) -> Command {
    let mut command = Command::new(path);
    command
        .env_clear()
        .envs(environment(std::env::vars_os(), cfg!(windows)));
    command
}
