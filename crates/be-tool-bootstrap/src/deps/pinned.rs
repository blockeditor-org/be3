//! Every file pinned anywhere that the CDN serves: the hosted dependencies' files, every crate
//! Cargo.lock names, the sysroots' Ubuntu packages and PDFium's repositories, each with where
//! upstream serves it.

use std::collections::BTreeMap;

use be_lib_deps::{PACKAGES, PDFIUM, Pinned, packages, pdfium};

use super::{Declared, Lock};
use crate::{Result, repository};

/// The hosted files `lock` pins.
pub fn of_lock(manifest: &BTreeMap<String, Declared>, lock: &Lock) -> Vec<Pinned> {
    let mut found = Vec::new();
    for (name, (_, files)) in lock {
        if !manifest.get(name).is_some_and(|declared| declared.hosted) {
            continue;
        }
        for (file, locked) in files {
            found.push(Pinned {
                sha256: locked.sha256.clone(),
                size: locked.size,
                url: locked.url.clone(),
                what: if file.is_empty() {
                    name.clone()
                } else {
                    format!("{name} {file}")
                },
            });
        }
    }
    found
}

/// Every hosted file, once each.
pub fn all(manifest: &BTreeMap<String, Declared>, lock: &Lock) -> Result<Vec<Pinned>> {
    let mut pinned: BTreeMap<String, Pinned> = BTreeMap::new();
    let mut add = |each: Pinned| {
        pinned.entry(each.sha256.clone()).or_insert(each);
    };
    for each in of_lock(manifest, lock) {
        add(each);
    }
    let read = |path: &str| {
        std::fs::read_to_string(repository().join(path))
            .map_err(|error| format!("could not read {path}: {error}"))
    };
    let sizes = be_lib_crate_pins::pinned_sizes(&read(be_lib_crate_pins::DOWNLOADS_PATH)?);
    for (key, crate_) in be_lib_crate_pins::locked(&read("Cargo.lock")?) {
        let size = *sizes.get(&key).ok_or_else(|| {
            format!(
                "{} pins no size for {key}",
                be_lib_crate_pins::DOWNLOADS_PATH
            )
        })?;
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
