use std::process::{Command, ExitCode};

use crate::download::{fetch_https, is_executable, make_executable};
use crate::platform::triple;
use crate::{Result, buck, partial_path, repository};

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let bundle = credentials().require(
        "be needs the agent credentials the app copies for it (projects/be3/guides/tracker.md).",
    )?;
    let be = ensure()?;
    let mut command = Command::new(be);
    command.args(arguments);
    for name in [
        "BE3_SERVER",
        "BE3_ORGANIZATION",
        "BE3_WORKSPACE",
        "BE3_TOKEN",
        "BE3_RECOVERY_PHRASE",
    ] {
        command.env_remove(name);
    }
    command.env("BE3_AGENT_CREDENTIALS", bundle);
    if let Some(key) = gateway().stored() {
        command.env("BE3_AUTHORIZATION", key);
    }
    buck::exec(command)
}

/// Where deployments put `be` (projects/be3/guides/hosting.md, Deploying): `live/be-release` names the build the
/// server runs, and `data/<build>/be-<triple>/` holds its `be` and `build-info.json`. Nothing is
/// pinned: the server refuses a `be` from another build, so this always asks which one is live,
/// and trusts the CDN for the bytes.
const MIRROR: &str = "https://be3.pfg.pw";

pub fn ensure() -> Result<std::path::PathBuf> {
    let release = live_release()?;
    let destination = repository().join(format!("target/tools/be-{release}/be"));
    let directory = destination.parent().unwrap_or(repository()).to_path_buf();
    let metadata = directory.join("build-info.json");
    if is_executable(&destination) && metadata.is_file() {
        return Ok(destination);
    }
    let triple = triple();
    let base = format!("{MIRROR}/data/{release}/be-{triple}");
    eprintln!("Downloading be {release} from {base}/be...");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
    let partial_metadata = partial_path(&metadata);
    fetch(&format!("{base}/build-info.json"), &partial_metadata)?;
    std::fs::rename(&partial_metadata, &metadata)
        .map_err(|error| format!("could not write {}: {error}", metadata.display()))?;
    let partial = partial_path(&destination);
    fetch(&format!("{base}/be"), &partial)?;
    make_executable(&partial)?;
    std::fs::rename(&partial, &destination)
        .map_err(|error| format!("could not write {}: {error}", destination.display()))?;
    eprintln!("Installed be {release} at {}", destination.display());
    Ok(destination)
}

/// The build `live/be-release` names, a Git tree hash.
fn live_release() -> Result<String> {
    let path = repository().join("target/tools/be-release");
    std::fs::create_dir_all(path.parent().unwrap_or(repository()))
        .map_err(|error| format!("could not create {}: {error}", path.display()))?;
    let partial = partial_path(&path);
    let _ = std::fs::remove_file(&partial);
    if !fetch_https(&partial, &format!("{MIRROR}/live/be-release"))? {
        let _ = std::fs::remove_file(&partial);
        return Err(format!(
            "Could not download {MIRROR}/live/be-release, which names the build the server runs: \
             no deploy has published it yet, or the mirror cannot be reached (projects/be3/guides/tracker.md)."
        ));
    }
    let read = std::fs::read_to_string(&partial);
    let _ = std::fs::remove_file(&partial);
    let release = read
        .map_err(|error| format!("could not read {}: {error}", partial.display()))?
        .trim()
        .to_owned();
    if release.is_empty()
        || !release
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        return Err(format!(
            "{MIRROR}/live/be-release does not name a build: '{release}'"
        ));
    }
    Ok(release)
}

fn fetch(url: &str, destination: &std::path::Path) -> Result<()> {
    let _ = std::fs::remove_file(destination);
    if fetch_https(destination, url)? {
        return Ok(());
    }
    let _ = std::fs::remove_file(destination);
    Err(format!(
        "Could not download {url}. Has be been deployed for this platform ({})?",
        triple()
    ))
}

/// The JSON bundle the app copies for an agent, which `be` reads from `BE3_AGENT_CREDENTIALS`.
fn credentials() -> be_lib_prompt::Saved<'static> {
    be_lib_prompt::Saved {
        variable: "BE3_AGENT_CREDENTIALS",
        name: "agent-credentials",
        what: "the agent credentials JSON",
        checkout: Some(repository()),
    }
}

/// The API gateway's `Be3-Gateway-Authorization` header, for the tracker's server.
fn gateway() -> be_lib_prompt::Saved<'static> {
    be_lib_prompt::Saved {
        variable: "BE3_AUTHORIZATION",
        name: "gateway-authorization",
        what: "api.be3.pfg.pw gateway key",
        checkout: Some(repository()),
    }
}
