//! Every file pinned anywhere that the CDN serves: the hosted dependencies' files, every crate
//! Cargo.lock names, the sysroots' Ubuntu packages and PDFium's repositories, each with where
//! upstream serves it.

use std::collections::BTreeMap;

use super::{Declared, Lock};
use crate::{Result, repository};

/// The sysroots' Ubuntu packages, which ./scripts/verify resolves.
pub const PACKAGES: &str = "third-party/sysroot/packages.bzl";
/// PDFium's repositories, which `./scripts/buck run //:pdfium` writes.
pub const PDFIUM: &str = "third-party/pdfium/sources.bzl";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pinned {
    pub sha256: String,
    pub size: u64,
    /// Where upstream serves it; none for a file we built.
    pub url: Option<String>,
    /// What it is, for messages.
    pub what: String,
}

/// Every hosted file, once each.
pub fn all(manifest: &BTreeMap<String, Declared>, lock: &Lock) -> Result<Vec<Pinned>> {
    let mut pinned: BTreeMap<String, Pinned> = BTreeMap::new();
    let mut add = |each: Pinned| {
        pinned.entry(each.sha256.clone()).or_insert(each);
    };
    for (name, (_, files)) in lock {
        if !manifest.get(name).is_some_and(|declared| declared.hosted) {
            continue;
        }
        for (file, locked) in files {
            add(Pinned {
                sha256: locked.sha256.clone(),
                size: locked.size,
                url: locked.url.clone(),
                what: if file.is_empty() { name.clone() } else { format!("{name} {file}") },
            });
        }
    }
    let read = |path: &str| {
        std::fs::read_to_string(repository().join(path)).map_err(|error| format!("could not read {path}: {error}"))
    };
    let sizes = be_lib_crate_pins::pinned_sizes(&read(be_lib_crate_pins::DOWNLOADS_PATH)?);
    for (key, crate_) in be_lib_crate_pins::locked(&read("Cargo.lock")?) {
        let size = *sizes
            .get(&key)
            .ok_or_else(|| format!("{} pins no size for {key}", be_lib_crate_pins::DOWNLOADS_PATH))?;
        add(Pinned {
            sha256: crate_.sha256.clone(),
            size,
            url: Some(crate_.url()),
            what: format!("crate {key}"),
        });
    }
    for each in packages(&read(PACKAGES)?)? {
        add(each);
    }
    for each in pdfium(&read(PDFIUM)?)? {
        add(each);
    }
    Ok(pinned.into_values().collect())
}

/// packages.bzl's `("NAME", "URL", "SHA256", SIZE),` lines.
pub fn packages(text: &str) -> Result<Vec<Pinned>> {
    let mut found = Vec::new();
    for line in text.lines().map(str::trim) {
        let Some(inner) = line.strip_prefix('(').and_then(|rest| rest.strip_suffix("),")) else {
            continue;
        };
        let parts: Vec<&str> = inner.split(", ").collect();
        let [name, url, sha256, size] = parts.as_slice() else {
            return Err(format!("{PACKAGES} has a line that is not a package: {line}"));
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
pub fn pdfium(text: &str) -> Result<Vec<Pinned>> {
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
            size = Some(value.parse::<u64>().map_err(|_| format!("{PDFIUM}: {line}"))?);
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
