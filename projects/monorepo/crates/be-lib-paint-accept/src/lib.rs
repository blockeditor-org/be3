//! The one way the tools accept paintings: projects/monorepo/crates/be-tool-verify for `./scripts/verify` and
//! projects/monorepo/crates/be-tool-bootstrap for `./scripts/test --update`.
//!
//! A painting test's compare (projects/be3/crates/be-tool-paint-compare) writes, into its output, `changed/`,
//! each painting that is new or differs from the accepted one with a `.why`, and `used/`, the
//! SHA-256 of the accepted painting it compared each with (that of nothing when there was none).
//! A changed painting is accepted into its crate's `snapshots/` only while that file still has
//! the hash it was compared with; otherwise it changed after the test compared it, as when it was
//! edited or accepted since, and is stale: writing it would overwrite that change.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What a test's compare found to accept in one package.
#[derive(Debug, Default, PartialEq)]
pub struct Accepted {
    /// The paintings to accept, by name.
    pub changed: Vec<Changed>,
    /// The accepted paintings, in the package's `snapshots/`, that changed after the test compared
    /// them, so that what it made is left out.
    pub stale: Vec<PathBuf>,
}

/// A painting to accept.
#[derive(Debug, PartialEq)]
pub struct Changed {
    /// What the test made, in the compare's `changed/`.
    pub painting: PathBuf,
    /// Where it is accepted, in the package's `snapshots/`.
    pub to: PathBuf,
    /// What changed, from its `.why`.
    pub why: String,
}

impl Changed {
    /// Copies the painting into the package's `snapshots/`.
    pub fn write(&self) -> io::Result<()> {
        if let Some(parent) = self.to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&self.painting, &self.to).map(drop)
    }
}

/// The paintings a test's compare kept in `out` (its `changed/` and `used/`) for the package at
/// `package`, split into those to accept and those that are stale. It writes nothing.
pub fn accept(package: &Path, out: &Path) -> Accepted {
    let mut accepted = Accepted::default();
    for painting in paintings(&out.join("changed")) {
        let Some(name) = painting.file_name() else {
            continue;
        };
        let compared = fs::read_to_string(out.join("used").join(name)).unwrap_or_default();
        let to = package.join("snapshots").join(name);
        if compared.trim() != be_lib_sha256::sha256(&fs::read(&to).unwrap_or_default()) {
            accepted.stale.push(to);
            continue;
        }
        let mut why = painting.as_os_str().to_owned();
        why.push(".why");
        let why = fs::read_to_string(PathBuf::from(why)).unwrap_or_default();
        accepted.changed.push(Changed {
            painting,
            to,
            why: why.trim_end().to_owned(),
        });
    }
    accepted
}

/// The `.paint` files in `directory`, sorted; none when it cannot be read.
pub fn paintings(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "paint")
        })
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests;
