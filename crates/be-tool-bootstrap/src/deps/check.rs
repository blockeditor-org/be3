//! What is newer upstream, by the `check` a dependency declares, and what cargo would update; and
//! whether the CDN serves every hosted file.

use std::collections::BTreeMap;
use std::process::{Command, ExitCode, Stdio};
use std::sync::Mutex;

use serde_json::Value;

use super::{CDN, Declared, read_lock, read_manifest};
use crate::download::curl_error;
use crate::{Result, cargo, lock, repository};

fn get(url: &str) -> Result<String> {
    let output = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--location", "--connect-timeout", "30", url])
        .output()
        .map_err(curl_error)?;
    if !output.status.success() {
        return Err(format!("{url}: {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn json(url: &str) -> Result<Value> {
    serde_json::from_str(&get(url)?).map_err(|error| format!("{url} answered something other than JSON: {error}"))
}

/// The latest release of `name`, as its `check` says to find it:
/// - `{"github": "OWNER/REPO", "tag": "v{version}"}`: the repository's latest release, its tag
///   read through `tag`;
/// - `{"npm": "PACKAGE"}`: the registry's latest version;
/// - `{"node": "MAJOR"}`: the newest release of that major version;
/// - `{"rust": "stable"}`: the channel's release.
pub fn latest(name: &str, check: &Value, _declared: &Declared) -> Result<String> {
    if let Some(repository) = check.get("github").and_then(Value::as_str) {
        let release = json(&format!("https://api.github.com/repos/{repository}/releases/latest"))?;
        let tag = release["tag_name"].as_str().ok_or(format!("{repository}'s latest release has no tag"))?;
        let pattern = check.get("tag").and_then(Value::as_str).unwrap_or("{version}");
        let (prefix, suffix) = pattern.split_once("{version}").unwrap_or((pattern, ""));
        return tag
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
            .map(str::to_owned)
            .ok_or_else(|| format!("{repository}'s latest tag, {tag}, is not {pattern}"));
    }
    if let Some(package) = check.get("npm").and_then(Value::as_str) {
        let latest = json(&format!("https://registry.npmjs.org/{package}/latest"))?;
        return latest["version"].as_str().map(str::to_owned).ok_or(format!("npm names no version of {package}"));
    }
    if let Some(major) = check.get("node").and_then(Value::as_str) {
        let releases = json("https://nodejs.org/dist/index.json")?;
        return releases
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|release| release["version"].as_str())
            .find_map(|version| version.strip_prefix(&format!("v{major}.")).map(|rest| format!("{major}.{rest}")))
            .ok_or_else(|| format!("Node has no release of {major}"));
    }
    if let Some(channel) = check.get("rust").and_then(Value::as_str) {
        let url = format!("https://static.rust-lang.org/dist/channel-rust-{channel}.toml");
        let manifest = get(&url)?;
        return manifest
            .lines()
            .skip_while(|line| line.trim() != "[pkg.rust]")
            .find_map(|line| line.trim().strip_prefix("version = \""))
            .and_then(|rest| rest.split([' ', '"']).next())
            .map(str::to_owned)
            .ok_or_else(|| format!("{url} names no Rust version"));
    }
    Err(format!("{name}'s check is not one ./scripts/deps knows: {check}"))
}

pub fn outdated() -> Result<ExitCode> {
    let manifest = read_manifest()?;
    let mut checked: BTreeMap<String, (String, String)> = BTreeMap::new();
    for (name, declared) in &manifest {
        let Some(check) = &declared.check else {
            continue;
        };
        let label = declared.group.clone().unwrap_or_else(|| name.clone());
        match latest(name, check, declared) {
            Ok(latest) if latest != declared.version => {
                checked.insert(label, (declared.version.clone(), latest));
            }
            Ok(_) => {}
            Err(error) => eprintln!("{name}: {error}"),
        }
    }
    if checked.is_empty() {
        println!("Every dependency with a check is at its latest release.");
    }
    for (name, (current, latest)) in &checked {
        println!("{name}: {current} -> {latest} (./scripts/deps update {name})");
    }
    let unchecked: Vec<&str> = manifest
        .iter()
        .filter(|(_, declared)| declared.check.is_none() && declared.group.is_none())
        .map(|(name, _)| name.as_str())
        .collect();
    println!("Not checked, so look by hand: {}.", unchecked.join(", "));
    println!("\nCrates (Cargo.toml; cargo update or a new version there, then ./scripts/buckify):");
    let cargo = cargo::ensure()?;
    let status = lock::cargo_command(repository(), &cargo, &cargo::version()?)?
        .args(["update", "--workspace", "--dry-run", "--verbose"])
        .stdout(Stdio::inherit())
        .status()
        .map_err(|error| format!("could not run {}: {error}", cargo.display()))?;
    if !status.success() {
        return Err("cargo could not say what it would update; it says why above.".to_owned());
    }
    Ok(ExitCode::SUCCESS)
}

/// Asks the CDN for every hosted file, several at once.
pub fn hosted() -> Result<ExitCode> {
    let manifest = read_manifest()?;
    let lock = read_lock()?;
    let pinned = super::pinned::all(&manifest, &lock)?;
    let total = pinned.len();
    let queue = Mutex::new(pinned.iter());
    let missing = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..16 {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().map(|mut queue| queue.next());
                    let Ok(Some(each)) = next else {
                        break;
                    };
                    let url = format!("{CDN}{}", each.sha256);
                    let found = Command::new("curl")
                        .args(["--silent", "--fail", "--head", "--retry", "2", "--output", "/dev/null", &url])
                        .status()
                        .is_ok_and(|status| status.success());
                    if !found && let Ok(mut missing) = missing.lock() {
                        missing.push(format!("{url} ({})", each.what));
                    }
                }
            });
        }
    });
    let missing = missing.into_inner().unwrap_or_default();
    if missing.is_empty() {
        println!("The CDN serves all {total} hosted files.");
        return Ok(ExitCode::SUCCESS);
    }
    Err(format!(
        "The CDN lacks {} of {total} hosted files (./scripts/deps mirror uploads them):\n  {}",
        missing.len(),
        missing.join("\n  ")
    ))
}
