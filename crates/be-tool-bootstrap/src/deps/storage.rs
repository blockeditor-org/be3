//! The Bunny storage zone behind the CDN, spoken to with curl as every download here is. Its API
//! takes the zone's password as an `AccessKey` header, which is handed to curl on its standard
//! input so that it is never in a command line, and checks a `Checksum` header, the uppercase
//! SHA-256, on every upload. Listing the zone answers each file's name and checksum, so one call
//! says what is missing.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::Mutex;

use super::{Pinned, STORAGE};
use crate::download::curl_error;
use crate::{Result, repository};

/// The zone's password, as every tool's keys are kept (be_lib_prompt::Saved).
pub fn key() -> Result<String> {
    be_lib_prompt::Saved {
        variable: "BE3_DEPS_STORAGE_KEY",
        name: "deps-storage-key",
        what: "be-dependencies storage zone password",
        checkout: Some(repository()),
    }
    .require(
        "Uploading third-party files to our CDN needs the be-dependencies Bunny storage zone's \
         password (guides/dependencies.md).",
    )
}

fn curl(key: &str, arguments: &[&str]) -> Result<std::process::Output> {
    let mut child = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--retry", "4", "--retry-connrefused"])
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
    child.wait_with_output().map_err(|error| format!("could not run curl: {error}"))
}

/// Every file in the zone, by name, with its SHA-256.
pub fn list(key: &str) -> Result<BTreeMap<String, String>> {
    let output = curl(key, &[STORAGE])?;
    if !output.status.success() {
        return Err(format!(
            "Could not list {STORAGE}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let listed: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("{STORAGE} answered something other than a listing: {error}"))?;
    Ok(listed
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["IsDirectory"] != serde_json::Value::Bool(true))
        .filter_map(|entry| {
            Some((
                entry["ObjectName"].as_str()?.to_owned(),
                entry["Checksum"].as_str().unwrap_or_default().to_ascii_lowercase(),
            ))
        })
        .collect())
}

fn upload(key: &str, pinned: &Pinned) -> Result<()> {
    let sources: Vec<String> = pinned.url.iter().cloned().collect();
    let path = super::fetch(&pinned.sha256, &sources, true)
        .map_err(|error| format!("{}: {error}", pinned.what))?;
    let path = path.to_string_lossy().into_owned();
    let url = format!("{STORAGE}{}", pinned.sha256);
    let checksum = format!("Checksum: {}", pinned.sha256.to_ascii_uppercase());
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
            "Could not upload {} to {url}: {}",
            pinned.what,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    // Uploaded, it is served from the CDN: keeping every file here too would only fill the disk.
    let _ = std::fs::remove_file(&path);
    Ok(())
}

/// Uploads each of `pinned` the zone does not hold, several at once, and fails on a file the zone
/// holds under its hash with other bytes.
pub fn upload_missing(pinned: &[Pinned]) -> Result<()> {
    let key = key()?;
    let listed = list(&key)?;
    let mut missing = Vec::new();
    for each in pinned {
        match listed.get(&each.sha256) {
            Some(checksum) if checksum.is_empty() || *checksum == each.sha256 => {}
            Some(checksum) => {
                return Err(format!(
                    "{STORAGE}{} holds other bytes (SHA-256 {checksum}); delete it, then run ./scripts/deps mirror.",
                    each.sha256
                ));
            }
            None => missing.push(each),
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    let total = missing.len();
    let bytes: u64 = missing.iter().map(|each| each.size).sum();
    eprintln!("Uploading {total} files, {} MB, to {STORAGE}...", bytes / 1_000_000);
    let queue = Mutex::new(missing.into_iter().enumerate());
    let failures = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().map(|mut queue| queue.next());
                    let Ok(Some((index, each))) = next else {
                        break;
                    };
                    match upload(&key, each) {
                        Ok(()) => eprintln!("[{}/{total}] {}", index + 1, each.what),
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
    if !failures.is_empty() {
        return Err(format!("{} of {total} uploads failed; the first: {}", failures.len(), failures[0]));
    }
    Ok(())
}
