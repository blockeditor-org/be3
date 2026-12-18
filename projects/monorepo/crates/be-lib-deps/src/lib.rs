//! The CDN every third-party file we may redistribute is served from, by its SHA-256
//! (projects/monorepo/guides/dependencies.md), and the Bunny storage zone behind it.
//!
//! A file is uploaded before anything pins it: each tool that writes a pin (the bootstrap's
//! `./scripts/deps` and crate lock step, projects/monorepo/crates/be-tool-verify for the sysroots' packages and
//! projects/monorepo/crates/be-tool-buck for PDFium's repositories) uploads the files it newly pins with
//! [`upload`] or [`publish`] and writes the pin only once they are there, so every file a pin
//! names is on the CDN and no build has to ask.
//!
//! The zone is spoken to with curl, as every download here is. Its API takes the zone's password
//! as an `AccessKey` header, which is handed to curl on its standard input so that it is never in
//! a command line, and checks a `Checksum` header, the uppercase SHA-256, on every upload.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// Where a hosted file is served, by its SHA-256, as third-party/dependencies.bzl's `CDN` says.
pub const CDN: &str = "https://be-deps.b-cdn.net/";
/// The storage zone behind [`CDN`].
pub const STORAGE: &str = "https://ny.storage.bunnycdn.com/be-dependencies/";
/// The sysroots' Ubuntu packages, which ./scripts/verify resolves.
pub const PACKAGES: &str = "third-party/sysroot/packages.bzl";
/// PDFium's repositories, which `./scripts/buck run //:pdfium` writes.
pub const PDFIUM: &str = "third-party/pdfium/sources.bzl";

/// A pinned file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pinned {
    pub sha256: String,
    pub size: u64,
    /// Where upstream serves it; none for a file we built.
    pub url: Option<String>,
    /// What it is, for messages.
    pub what: String,
}

/// A file on disk to upload.
pub struct Local<'a> {
    pub what: &'a str,
    pub sha256: &'a str,
    pub path: &'a Path,
}

/// Those of `now` whose SHA-256 none of `before` has: what a new list pins that the old did not.
pub fn new_files(before: &[Pinned], now: &[Pinned]) -> Vec<Pinned> {
    let old: BTreeSet<&str> = before.iter().map(|each| each.sha256.as_str()).collect();
    let mut seen = BTreeSet::new();
    now.iter()
        .filter(|each| !old.contains(each.sha256.as_str()) && seen.insert(each.sha256.clone()))
        .cloned()
        .collect()
}

/// packages.bzl's `("NAME", "URL", "SHA256", SIZE),` lines.
pub fn packages(text: &str) -> Result<Vec<Pinned>, String> {
    let mut found = Vec::new();
    for line in text.lines().map(str::trim) {
        let Some(inner) = line
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix("),"))
        else {
            continue;
        };
        let parts: Vec<&str> = inner.split(", ").collect();
        let [name, url, sha256, size] = parts.as_slice() else {
            return Err(format!(
                "{PACKAGES} has a line that is not a package: {line}"
            ));
        };
        let unquote = |text: &str| text.trim_matches('"').to_owned();
        found.push(Pinned {
            sha256: unquote(sha256),
            size: size.parse().map_err(|_| format!("{PACKAGES}: {line}"))?,
            url: Some(unquote(url)),
            what: format!("package {}", unquote(name)),
        });
    }
    Ok(found)
}

/// sources.bzl's repositories: each one's `"archive"`, `"sha256"` and `"size_bytes"`.
pub fn pdfium(text: &str) -> Result<Vec<Pinned>, String> {
    let mut found = Vec::new();
    let (mut archive, mut sha256, mut size) = (None, None, None);
    for line in text.lines().map(str::trim) {
        let value = |key: &str| {
            line.strip_prefix(&format!("\"{key}\": "))
                .map(|rest| rest.trim_end_matches(',').trim_matches('"').to_owned())
        };
        if let Some(value) = value("archive") {
            archive = Some(value);
        } else if let Some(value) = value("sha256") {
            sha256 = Some(value);
        } else if let Some(value) = value("size_bytes") {
            size = Some(
                value
                    .parse::<u64>()
                    .map_err(|_| format!("{PDFIUM}: {line}"))?,
            );
        }
        if let (Some(url), Some(hash), Some(bytes)) = (&archive, &sha256, size) {
            found.push(Pinned {
                sha256: hash.clone(),
                size: bytes,
                url: Some(url.clone()),
                what: format!("PDFium's {url}"),
            });
            (archive, sha256, size) = (None, None, None);
        }
    }
    Ok(found)
}

/// Where downloaded third-party files are kept in a checkout, each named by its SHA-256.
pub fn cache(checkout: &Path) -> PathBuf {
    checkout.join("target/tools/deps")
}

fn curl_error(error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        "curl was not found on PATH. Install curl.".to_owned()
    } else {
        format!("could not run curl: {error}")
    }
}

/// The SHA-256 of a file.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let file = std::fs::File::open(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    be_lib_sha256::sha256_read(file)
        .map(|(sha256, _)| sha256)
        .map_err(|error| format!("could not read {}: {error}", path.display()))
}

/// `pinned`, from the cache or else downloaded from its URL and checked against its SHA-256.
pub fn fetch(checkout: &Path, pinned: &Pinned) -> Result<PathBuf, String> {
    let directory = cache(checkout);
    let path = directory.join(&pinned.sha256);
    if path.is_file() && sha256_file(&path)? == pinned.sha256 {
        return Ok(path);
    }
    let url = pinned
        .url
        .as_deref()
        .ok_or_else(|| format!("nothing says where to download {} from", pinned.what))?;
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
    let partial = directory.join(format!("{}.{}.partial", pinned.sha256, std::process::id()));
    let output = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
        ])
        .args([
            "--connect-timeout",
            "30",
            "--retry",
            "4",
            "--retry-connrefused",
            "--output",
        ])
        .arg(&partial)
        .arg(url)
        .output()
        .map_err(curl_error)?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&partial);
        return Err(format!(
            "could not download {url}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let actual = sha256_file(&partial)?;
    if actual != pinned.sha256 {
        let _ = std::fs::remove_file(&partial);
        return Err(format!(
            "{url} has SHA-256 {actual}, not the {} pinned",
            pinned.sha256
        ));
    }
    std::fs::rename(&partial, &path)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(path)
}

/// The zone's password, as every tool's keys are kept (be_lib_prompt::Saved).
pub fn key(checkout: &Path) -> Result<String, String> {
    be_lib_prompt::Saved {
        variable: "BE3_DEPS_STORAGE_KEY",
        name: "deps-storage-key",
        what: "be-dependencies storage zone password",
        checkout: Some(checkout),
    }
    .require(
        "Pinning a third-party file uploads it to our CDN first, which needs the be-dependencies \
         Bunny storage zone's password (projects/monorepo/guides/dependencies.md).",
    )
}

fn curl(key: &str, arguments: &[&str]) -> Result<std::process::Output, String> {
    let mut child = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--retry",
            "4",
            "--retry-connrefused",
        ])
        .args(["--connect-timeout", "30", "--header", "@-"])
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(curl_error)?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(format!("AccessKey: {key}\n").as_bytes())
            .map_err(|error| format!("could not run curl: {error}"))?;
    }
    child
        .wait_with_output()
        .map_err(|error| format!("could not run curl: {error}"))
}

fn upload_one(key: &str, file: &Local) -> Result<(), String> {
    let actual = sha256_file(&file.path)?;
    if actual != file.sha256 {
        return Err(format!(
            "{} hashes to {actual}, not the {} it is pinned as; not uploading it",
            file.path.display(),
            file.sha256
        ));
    }
    let url = format!("{STORAGE}{}", file.sha256);
    let checksum = format!("Checksum: {}", file.sha256.to_ascii_uppercase());
    let path = file.path.to_string_lossy();
    let output = curl(
        key,
        &[
            "--request",
            "PUT",
            "--header",
            &checksum,
            "--header",
            "Content-Type: application/octet-stream",
            "--upload-file",
            &path,
            "--output",
            "/dev/null",
            &url,
        ],
    )?;
    if !output.status.success() {
        return Err(format!(
            "could not upload {} to {url}: {}",
            file.what,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

/// Uploads each of `files`, several at once, asking for the zone's key only when there are any.
/// The zone checks each one's bytes against its SHA-256.
pub fn upload(checkout: &Path, files: &[Local]) -> Result<(), String> {
    if files.is_empty() {
        return Ok(());
    }
    let key = key(checkout)?;
    let total = files.len();
    eprintln!("Uploading {total} files to {STORAGE}...");
    let queue = Mutex::new(files.iter().enumerate());
    let failures = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().map(|mut queue| queue.next());
                    let Ok(Some((index, file))) = next else {
                        break;
                    };
                    match upload_one(&key, file) {
                        Ok(()) => eprintln!("[{}/{total}] {}", index + 1, file.what),
                        Err(error) => {
                            eprintln!("[{}/{total}] {error}", index + 1);
                            if let Ok(mut failures) = failures.lock() {
                                failures.push(error);
                            }
                        }
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap_or_default();
    if let Some(first) = failures.first() {
        return Err(format!(
            "{} of {total} uploads failed; the first: {first}",
            failures.len()
        ));
    }
    Ok(())
}

/// Downloads each of `pinned` from upstream ([`fetch`]) and uploads it, then lets the cache go,
/// as the CDN serves it from then on.
pub fn publish(checkout: &Path, pinned: &[Pinned]) -> Result<(), String> {
    let mut paths = Vec::new();
    for each in pinned {
        paths.push(fetch(checkout, each).map_err(|error| format!("{}: {error}", each.what))?);
    }
    let files: Vec<Local> = pinned
        .iter()
        .zip(&paths)
        .map(|(each, path)| Local {
            what: &each.what,
            sha256: &each.sha256,
            path,
        })
        .collect();
    upload(checkout, &files)?;
    for path in &paths {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
