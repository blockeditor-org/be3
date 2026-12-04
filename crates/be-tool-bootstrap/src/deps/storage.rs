//! The Bunny storage zone behind the CDN, spoken to with curl as every download here is. Its API
//! takes the zone's password as an `AccessKey` header, which is handed to curl on its standard
//! input so that it is never in a command line, and checks a `Checksum` header, the uppercase
//! SHA-256, on every upload. What the zone lacks is asked of the CDN, which needs no key
//! (check.rs).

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

fn upload_one(key: &str, pinned: &Pinned) -> Result<()> {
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

/// Uploads each of `missing`, several at once. The zone checks each upload's bytes against its
/// SHA-256.
pub fn upload(missing: &[&Pinned]) -> Result<()> {
    let key = key()?;
    let total = missing.len();
    let bytes: u64 = missing.iter().map(|each| each.size).sum();
    eprintln!("Uploading {total} files, {} MB, to {STORAGE}...", bytes / 1_000_000);
    let queue = Mutex::new(missing.iter().enumerate());
    let failures = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().map(|mut queue| queue.next());
                    let Ok(Some((index, each))) = next else {
                        break;
                    };
                    match upload_one(&key, each) {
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
