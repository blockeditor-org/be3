//! Third-party dependencies (projects/monorepo/guides/dependencies.md): third-party/dependencies.json declares each
//! one that is not a crate or one of the sysroots' Ubuntu packages, and
//! third-party/dependencies.lock.json pins each of its files by URL, SHA-256 and size, which
//! third-party/dependencies.bzl turns into downloads. Every file we may redistribute, those and the
//! crates, packages and PDFium repositories their generators pin, is served from our CDN by its
//! SHA-256, from the Bunny storage zone [`STORAGE`].
//!
//! [`ensure`], which ./scripts/verify, ./scripts/ci and ./scripts/buckify run before buck2 after the
//! crates' lock step (lock.rs), pins what the declarations name, uploading each new file before the
//! lock names it, as every tool that pins a file does (projects/monorepo/crates/be-lib-deps). `./scripts/deps` runs the
//! rest.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::download::{download_verified, fetch_https, sha256_file};
use crate::{Result, partial_path, repository, write_if_changed};

mod check;
mod json;
mod pinned;

pub const MANIFEST: &str = "third-party/dependencies.json";
pub const LOCK: &str = "third-party/dependencies.lock.json";
pub use be_lib_deps::{CDN, Pinned};

const USAGE: &str = "Usage: ./scripts/deps COMMAND
  lock                     pin what third-party/dependencies.json declares and upload it
  update NAME [VERSION]    move a dependency, or every one in group NAME, to VERSION (the latest
                           release, where its check says how to find one), then lock
  outdated                 list newer releases, and what cargo would update
  pin NAME FILE PATH       pin PATH as FILE of NAME, a dependency with no URL (one we build)
  mirror                   ask the CDN about every hosted file, and upload what it lacks
  check                    ask the CDN about every hosted file
  url NAME [FILE]          print where a file is downloaded from, its SHA-256 and size";

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments.as_slice() {
        ["lock"] => ensure(false).map(|()| ExitCode::SUCCESS),
        ["update", name] => update(name, None),
        ["update", name, version] => update(name, Some(version)),
        ["outdated"] => check::outdated(),
        ["pin", name, file, path] => pin(name, file, Path::new(path)),
        ["mirror"] => audit(false),
        ["check"] => audit(true),
        ["url", name] => print_url(name, ""),
        ["url", name, file] => print_url(name, file),
        _ => Err(USAGE.to_owned()),
    }
}

/// A dependency as third-party/dependencies.json declares it.
pub struct Declared {
    pub version: String,
    /// Where upstream serves each file, with `{version}` and `{file}` in it; none for a file we
    /// build ourselves, which `./scripts/deps pin` pins.
    pub url: Option<String>,
    pub files: Vec<String>,
    pub hosted: bool,
    pub group: Option<String>,
    pub check: Option<Value>,
    pub version_in: Vec<String>,
}

/// A file as third-party/dependencies.lock.json pins it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub url: Option<String>,
    pub sha256: String,
    pub size: u64,
}

pub type Lock = BTreeMap<String, (String, BTreeMap<String, File>)>;

pub fn expand(url: &str, version: &str, file: &str) -> String {
    url.replace("{version}", version).replace("{file}", file)
}

fn read_json(path: &str) -> Result<Value> {
    let text = std::fs::read_to_string(repository().join(path))
        .map_err(|error| format!("could not read {path}: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("{path} is not JSON: {error}"))
}

pub fn read_manifest() -> Result<BTreeMap<String, Declared>> {
    parse_manifest(&read_json(MANIFEST)?)
}

pub fn parse_manifest(value: &Value) -> Result<BTreeMap<String, Declared>> {
    let object = value
        .as_object()
        .ok_or(format!("{MANIFEST} is not an object"))?;
    let mut declared = BTreeMap::new();
    for (name, entry) in object {
        let string = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
        let strings = |key: &str| -> Vec<String> {
            entry
                .get(key)
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        if string("license").is_none() {
            return Err(format!("{MANIFEST}: {name} names no license"));
        }
        let mut files = strings("files");
        if files.is_empty() {
            files.push(String::new());
        }
        declared.insert(
            name.clone(),
            Declared {
                version: string("version").unwrap_or_default(),
                url: string("url"),
                files,
                hosted: entry.get("hosted").and_then(Value::as_bool).unwrap_or(true),
                group: string("group"),
                check: entry.get("check").cloned(),
                version_in: strings("version_in"),
            },
        );
    }
    Ok(declared)
}

pub fn read_lock() -> Result<Lock> {
    parse_lock(&read_json(LOCK)?)
}

pub fn parse_lock(value: &Value) -> Result<Lock> {
    let object = value
        .as_object()
        .ok_or(format!("{LOCK} is not an object"))?;
    let mut lock = Lock::new();
    for (name, entry) in object {
        let version = entry
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let mut files = BTreeMap::new();
        for (file, pinned) in entry
            .get("files")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let sha256 = pinned
                .get("sha256")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let size = pinned.get("size").and_then(Value::as_u64);
            let (true, Some(size)) = (is_sha256(sha256), size) else {
                return Err(format!("{LOCK}: {name}'s {file:?} has no SHA-256 and size"));
            };
            files.insert(
                file.clone(),
                File {
                    url: pinned.get("url").and_then(Value::as_str).map(str::to_owned),
                    sha256: sha256.to_owned(),
                    size,
                },
            );
        }
        lock.insert(name.clone(), (version, files));
    }
    Ok(lock)
}

pub fn render_lock(lock: &Lock) -> String {
    let mut object = Map::new();
    for (name, (version, files)) in lock {
        let mut entry = Map::new();
        if !version.is_empty() {
            entry.insert("version".to_owned(), Value::from(version.as_str()));
        }
        let mut pinned = Map::new();
        for (file, locked) in files {
            let mut value = Map::new();
            if let Some(url) = &locked.url {
                value.insert("url".to_owned(), Value::from(url.as_str()));
            }
            value.insert("sha256".to_owned(), Value::from(locked.sha256.as_str()));
            value.insert("size".to_owned(), Value::from(locked.size));
            pinned.insert(file.clone(), Value::Object(value));
        }
        entry.insert("files".to_owned(), Value::Object(pinned));
        object.insert(name.clone(), Value::Object(entry));
    }
    json::render(&Value::Object(object))
}

pub fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// A pinned file of a dependency: where to download it (the CDN for a hosted one, falling back to
/// upstream), its SHA-256 and size. The bootstrap's own downloads, buck2 and cargo, come from here.
pub fn locked(name: &str, file: &str) -> Result<(Vec<String>, String, u64)> {
    let manifest = read_manifest()?;
    let declared = manifest
        .get(name)
        .ok_or_else(|| format!("{MANIFEST} declares no {name}"))?;
    let lock = read_lock()?;
    let pinned = lock
        .get(name)
        .and_then(|(_, files)| files.get(file))
        .ok_or_else(|| format!("{LOCK} pins no {file:?} of {name}: run ./scripts/deps lock"))?;
    let mut sources = Vec::new();
    if declared.hosted {
        sources.push(format!("{CDN}{}", pinned.sha256));
    }
    sources.extend(pinned.url.clone());
    Ok((sources, pinned.sha256.clone(), pinned.size))
}

pub fn version(name: &str) -> Result<String> {
    read_manifest()?
        .remove(name)
        .map(|declared| declared.version)
        .ok_or_else(|| format!("{MANIFEST} declares no {name}"))
}

fn print_url(name: &str, file: &str) -> Result<ExitCode> {
    let (sources, sha256, size) = locked(name, file)?;
    println!(
        "{} {sha256} {size}",
        sources.first().map_or("", String::as_str)
    );
    Ok(ExitCode::SUCCESS)
}

/// Where a downloaded file is kept, by its SHA-256, so that pinning and uploading it fetch it once.
fn cache() -> PathBuf {
    be_lib_deps::cache(repository())
}

/// The file whose SHA-256 is `sha256`, from the cache or else from `sources` in turn, showing
/// curl's progress unless `quiet`.
pub fn fetch(sha256: &str, sources: &[String], quiet: bool) -> Result<PathBuf> {
    let path = cache().join(sha256);
    if path.is_file() && sha256_file(&path)? == sha256 {
        return Ok(path);
    }
    let (first, rest) = sources
        .split_first()
        .ok_or_else(|| format!("nothing says where to download the file {sha256} from"))?;
    std::fs::create_dir_all(cache())
        .map_err(|error| format!("could not create {}: {error}", cache().display()))?;
    let partial = partial_path(&path);
    download_verified(first, &partial, sha256, rest, quiet)?;
    std::fs::rename(&partial, &path)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(path)
}

/// Downloads `url`, whose hash is not known yet, into the cache: its SHA-256 and size.
fn fetch_new(url: &str) -> Result<File> {
    std::fs::create_dir_all(cache())
        .map_err(|error| format!("could not create {}: {error}", cache().display()))?;
    let partial = partial_path(&cache().join("new"));
    eprintln!("Downloading {url}...");
    if !fetch_https(&partial, url)? {
        let _ = std::fs::remove_file(&partial);
        return Err(format!("Could not download {url}."));
    }
    let file = keep(&partial)?;
    Ok(File {
        url: Some(url.to_owned()),
        ..file
    })
}

/// Moves `path` into the cache under its SHA-256.
fn keep(path: &Path) -> Result<File> {
    let sha256 = sha256_file(path)?;
    let size = std::fs::metadata(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?
        .len();
    let destination = cache().join(&sha256);
    std::fs::rename(path, &destination)
        .or_else(|_| std::fs::copy(path, &destination).map(drop))
        .map_err(|error| format!("could not write {}: {error}", destination.display()))?;
    Ok(File {
        url: None,
        sha256,
        size,
    })
}

/// What is wrong with the declarations as they stand, without the network: a group's versions
/// differ, a file that must name the version does not, or a declared file is not pinned.
pub fn lint(manifest: &BTreeMap<String, Declared>) -> Result<()> {
    let mut problems = Vec::new();
    let mut groups: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    for (name, declared) in manifest {
        if let Some(group) = &declared.group {
            match groups.get(group.as_str()) {
                Some((other, version)) if *version != declared.version => problems.push(format!(
                    "{name} is version {}, but {other}, in the same group {group}, is {version}",
                    declared.version
                )),
                Some(_) => {}
                None => {
                    groups.insert(group, (name, &declared.version));
                }
            }
        }
        for path in &declared.version_in {
            let text = std::fs::read_to_string(repository().join(path)).unwrap_or_default();
            if !text.contains(&format!("\"{}\"", declared.version)) {
                problems.push(format!(
                    "{path} does not name {name}'s version, \"{}\"",
                    declared.version
                ));
            }
        }
        if declared.url.is_none() && declared.check.is_some() {
            problems.push(format!(
                "{name} has no URL, so nothing can check for a newer release"
            ));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!("{MANIFEST}:\n  {}", problems.join("\n  ")))
}

/// The build files that may call http_archive and http_file themselves: dependencies.bzl, and the
/// rules that download what the crates', the sysroots' and PDFium's generated lists pin, each from
/// the CDN.
const DOWNLOADERS: [&str; 4] = [
    "third-party/dependencies.bzl",
    "projects/monorepo/buck/rust/third_party.bzl",
    "third-party/sysroot/defs.bzl",
    "third-party/pdfium/BUCK",
];

/// Every other build file that downloads something itself rather than through
/// third-party/dependencies.bzl, which is what declares and hosts it.
pub fn direct_downloads(repository: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![repository.join("projects"), repository.join("third-party")];
    let mut files = vec![repository.join("BUCK.v2")];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if !name.starts_with('.') && name != "node_modules" {
                    pending.push(path);
                }
            } else if name == "BUCK" || name.ends_with(".bzl") {
                files.push(path);
            }
        }
    }
    for path in files {
        let relative = path
            .strip_prefix(repository)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if DOWNLOADERS.contains(&relative.as_str()) || relative == be_lib_crate_pins::DOWNLOADS_PATH
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let calls = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with('#'))
            .any(|line| {
                ["http_archive", "http_file"].iter().any(|rule| {
                    line.match_indices(rule).any(|(at, _)| {
                        let before = line[..at].chars().next_back();
                        let after = line[at + rule.len()..].chars().next();
                        !before.is_some_and(|character| {
                            character.is_alphanumeric() || character == '_'
                        }) && matches!(after, Some('(' | ','))
                    })
                })
            });
        if calls {
            found.push(relative);
        }
    }
    found.sort();
    found
}

/// The files the lock lacks or pins at another URL than the declarations now name, and the
/// declared files with no URL that are not pinned at all.
fn stale(
    manifest: &BTreeMap<String, Declared>,
    lock: &Lock,
) -> (Vec<(String, String, String)>, Vec<String>) {
    let mut fetch = Vec::new();
    let mut unpinned = Vec::new();
    for (name, declared) in manifest {
        for file in &declared.files {
            let pinned = lock.get(name).and_then(|(_, files)| files.get(file));
            match (&declared.url, pinned) {
                (Some(url), pinned) => {
                    let url = expand(url, &declared.version, file);
                    if pinned.is_none_or(|pinned| pinned.url.as_deref() != Some(url.as_str())) {
                        fetch.push((name.clone(), file.clone(), url));
                    }
                }
                (None, None) => unpinned.push(format!("{name}'s {file:?}")),
                (None, Some(_)) => {}
            }
        }
    }
    (fetch, unpinned)
}

/// Pins every declared file the lock lacks, or pins at an older URL, by downloading it, and drops
/// what is no longer declared. Whether the lock changed.
fn relock(manifest: &BTreeMap<String, Declared>, lock: &mut Lock) -> Result<bool> {
    let (fetch, unpinned) = stale(manifest, lock);
    if !unpinned.is_empty() {
        return Err(format!(
            "{MANIFEST} declares files with no URL that {LOCK} does not pin: {}. \
             Pin each with ./scripts/deps pin NAME FILE PATH.",
            unpinned.join(", ")
        ));
    }
    let before = lock.clone();
    for (name, file, url) in fetch {
        let pinned = fetch_new(&url)?;
        eprintln!(
            "Pinned {name} {file:?}: {} bytes, {}",
            pinned.size, pinned.sha256
        );
        lock.entry(name).or_default().1.insert(file, pinned);
    }
    lock.retain(|name, _| manifest.contains_key(name));
    for (name, (version, files)) in lock.iter_mut() {
        let declared = &manifest[name];
        files.retain(|file, _| declared.files.contains(file));
        version.clone_from(&declared.version);
    }
    Ok(*lock != before)
}

/// Pins what third-party/dependencies.json declares and the lock lacks, uploading each new hosted
/// file before the lock names it ([`write_lock`]); under `check` it fails instead. ./scripts/verify,
/// ./scripts/ci and ./scripts/buckify run it before buck2, after the crates' lock step.
pub fn ensure(check: bool) -> Result<()> {
    let manifest_value = read_json(MANIFEST)?;
    let manifest = parse_manifest(&manifest_value)?;
    lint(&manifest)?;
    let direct = direct_downloads(repository());
    if !direct.is_empty() {
        return Err(format!(
            "These download with http_archive or http_file themselves; declare what they download in \
             {MANIFEST} and use third-party/dependencies.bzl (projects/monorepo/guides/dependencies.md): {}",
            direct.join(", ")
        ));
    }
    let canonical = json::render(&manifest_value);
    let manifest_text = std::fs::read_to_string(repository().join(MANIFEST)).unwrap_or_default();
    let lock = read_lock()?;
    let (fetch, unpinned) = stale(&manifest, &lock);
    if manifest_text.replace("\r\n", "\n") == canonical && fetch.is_empty() && unpinned.is_empty() {
        return Ok(());
    }
    if check {
        return Err(format!(
            "Out of date: {LOCK} with {MANIFEST}. Run ./scripts/deps lock, which pins and uploads what \
             it declares."
        ));
    }
    write_if_changed(&repository().join(MANIFEST), canonical.as_bytes())?;
    let mut relocked = lock.clone();
    relock(&manifest, &mut relocked)?;
    write_lock(&manifest, &lock, &relocked)
}

/// Writes `lock` over `before`, once each hosted file it pins that `before` does not is on our CDN
/// (projects/monorepo/crates/be-lib-deps): a file is uploaded before anything pins it.
fn write_lock(manifest: &BTreeMap<String, Declared>, before: &Lock, lock: &Lock) -> Result<()> {
    if lock == before {
        return Ok(());
    }
    let new = be_lib_deps::new_files(
        &pinned::of_lock(manifest, before),
        &pinned::of_lock(manifest, lock),
    );
    let mut paths = Vec::new();
    for each in &new {
        let sources: Vec<String> = each.url.iter().cloned().collect();
        paths.push(fetch(&each.sha256, &sources, true)?);
    }
    let files: Vec<be_lib_deps::Local> = new
        .iter()
        .zip(&paths)
        .map(|(each, path)| be_lib_deps::Local {
            what: &each.what,
            sha256: &each.sha256,
            path,
        })
        .collect();
    be_lib_deps::upload(repository(), &files)?;
    write_if_changed(&repository().join(LOCK), render_lock(lock).as_bytes())?;
    eprintln!("Updated {LOCK}.");
    Ok(())
}

/// `./scripts/deps check` and `mirror`: asks the CDN about every hosted file pinned anywhere, and
/// unless `check` uploads what it lacks, which only a file uploaded by hand going missing leaves.
fn audit(check: bool) -> Result<ExitCode> {
    let manifest = read_manifest()?;
    let lock = read_lock()?;
    let pinned = pinned::all(&manifest, &lock)?;
    let wanted: Vec<&Pinned> = pinned.iter().collect();
    let served = check::served(&wanted)?;
    let missing: Vec<Pinned> = pinned
        .iter()
        .filter(|each| !served.contains(&each.sha256))
        .cloned()
        .collect();
    if missing.is_empty() {
        println!("The CDN serves all {} hosted files.", pinned.len());
        return Ok(ExitCode::SUCCESS);
    }
    let named: Vec<String> = missing
        .iter()
        .map(|each| format!("{CDN}{} ({})", each.sha256, each.what))
        .collect();
    if check {
        return Err(format!(
            "The CDN lacks {} of {} hosted files (./scripts/deps mirror uploads them):\n  {}",
            missing.len(),
            pinned.len(),
            named.join("\n  ")
        ));
    }
    be_lib_deps::publish(repository(), &missing)?;
    println!("Uploaded {} files the CDN lacked.", missing.len());
    Ok(ExitCode::SUCCESS)
}

fn update(name: &str, version: Option<&str>) -> Result<ExitCode> {
    let mut value = read_json(MANIFEST)?;
    let manifest = parse_manifest(&value)?;
    let names: Vec<&String> = manifest
        .iter()
        .filter(|(each, declared)| *each == name || declared.group.as_deref() == Some(name))
        .map(|(each, _)| each)
        .collect();
    if names.is_empty() {
        return Err(format!("{MANIFEST} declares no dependency or group {name}"));
    }
    let version = match version {
        Some(version) => version.to_owned(),
        None => names
            .iter()
            .find_map(|each| manifest[*each].check.as_ref().map(|check| (each, check)))
            .ok_or_else(|| {
                format!("Nothing says how to find {name}'s latest release: give the version.")
            })
            .and_then(|(each, check)| check::latest(each, check, &manifest[*each]))?,
    };
    for each in &names {
        let declared = &manifest[*each];
        if declared.version == version {
            continue;
        }
        for path in &declared.version_in {
            let file = repository().join(path);
            let text = std::fs::read_to_string(&file)
                .map_err(|error| format!("could not read {path}: {error}"))?;
            let old = format!("\"{}\"", declared.version);
            if !text.contains(&old) {
                return Err(format!("{path} does not name {each}'s version, {old}"));
            }
            write_if_changed(
                &file,
                text.replace(&old, &format!("\"{version}\"")).as_bytes(),
            )?;
            eprintln!("Updated {path}.");
        }
        value[each.as_str()]["version"] = Value::from(version.as_str());
        eprintln!("{each}: {} -> {version}", declared.version);
    }
    write_if_changed(
        &repository().join(MANIFEST),
        json::render(&value).as_bytes(),
    )?;
    ensure(false)?;
    Ok(ExitCode::SUCCESS)
}

fn pin(name: &str, file: &str, path: &Path) -> Result<ExitCode> {
    let manifest = read_manifest()?;
    let declared = manifest
        .get(name)
        .ok_or_else(|| format!("{MANIFEST} declares no {name}"))?;
    if declared.url.is_some() {
        return Err(format!(
            "{name} has a URL, so ./scripts/deps lock pins it from there."
        ));
    }
    if !declared.files.iter().any(|each| each == file) {
        return Err(format!("{MANIFEST} declares no file {file:?} of {name}"));
    }
    std::fs::create_dir_all(cache())
        .map_err(|error| format!("could not create {}: {error}", cache().display()))?;
    let copy = partial_path(&cache().join("pin"));
    std::fs::copy(path, &copy)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let pinned = keep(&copy)?;
    eprintln!(
        "Pinned {name} {file:?}: {} bytes, {}",
        pinned.size, pinned.sha256
    );
    let before = read_lock()?;
    let mut lock = before.clone();
    let entry = lock.entry(name.to_owned()).or_default();
    entry.0.clone_from(&declared.version);
    entry.1.insert(file.to_owned(), pinned);
    write_lock(&manifest, &before, &lock)?;
    ensure(false)?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests;
