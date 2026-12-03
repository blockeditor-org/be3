//! Each crate's `schema.lock`, rewritten from its `Schema` types (be-wasm-schema-lock): new
//! members numbered, removed ones retired, and a change of names or ids a frozen type cannot
//! take refused (what its bytes may become is its frozen record's test's to check).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use be_wasm_schema_lock::{
    FILE, FROZEN_FILE, INTERFACES_FILE, Lock, Source, interfaces_in, update, update_interfaces,
};

use crate::{collect_rust_files, relative};

/// A crate's lockfile: where it is, what it holds, and what it should hold (`None`: no file,
/// as the crate has no `Schema` types).
struct Planned {
    path: PathBuf,
    old: Option<String>,
    new: Option<String>,
}

fn plan(root: &Path) -> Result<Vec<Planned>, Box<dyn Error>> {
    let crates = root.join("crates");
    if !crates.is_dir() {
        return Ok(Vec::new());
    }
    let mut directories: Vec<PathBuf> = fs::read_dir(&crates)?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect();
    directories.sort();
    let mut planned = Vec::new();
    let mut failures = Vec::new();
    for directory in directories {
        let path = directory.join(FILE);
        let old = match fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        let mut paths = Vec::new();
        collect_rust_files(&directory, &mut paths)?;
        paths.sort();
        let mut texts = Vec::new();
        for file in &paths {
            texts.push((relative(&directory, file), fs::read_to_string(file)?));
        }
        if old.is_none()
            && !texts
                .iter()
                .any(|(_, text)| text.contains("Schema") || text.contains("interface"))
        {
            continue;
        }
        let sources: Vec<Source> = texts
            .iter()
            .map(|(path, text)| Source { path, text })
            .collect();
        let shown = relative(root, &path);
        let result = Lock::parse(old.as_deref().unwrap_or_default())
            .map_err(|error| vec![error])
            .and_then(|old| update(&sources, &old));
        if let Ok(lock) = &result {
            failures.extend(
                orphaned_records(&directory, lock)?
                    .into_iter()
                    .map(|error| {
                        format!("{}: {error}", relative(root, &directory.join(FROZEN_FILE)))
                    }),
            );
        }
        match result {
            Ok(lock) => planned.push(Planned {
                path,
                old,
                new: (!lock.types.is_empty()).then(|| lock.to_text()),
            }),
            Err(errors) => {
                failures.extend(errors.into_iter().map(|error| format!("{shown}: {error}")));
            }
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "Schema types changed in ways their lockfile refuses:\n{}",
            failures.join("\n")
        )
        .into());
    }
    Ok(planned)
}

/// The records in the crate's `schema.frozen` (be-wasm-schema's frozen.rs) of no frozen type of
/// the crate: a frozen type is never removed or unfrozen, so it was renamed or moved, and its
/// record is renamed with it, from what its test prints.
fn orphaned_records(directory: &Path, lock: &Lock) -> Result<Vec<String>, Box<dyn Error>> {
    let text = match fs::read_to_string(directory.join(FROZEN_FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    Ok(text
        .lines()
        .filter_map(|line| line.strip_prefix("frozen "))
        .filter(|path| {
            let name = path.rsplit("::").next().unwrap_or(path);
            !lock.types.get(name).is_some_and(|entry| entry.is_frozen())
        })
        .map(|path| {
            format!(
                "a record of {path}, which is no frozen type of the crate: if it was renamed or moved, replace the record with the one its test prints"
            )
        })
        .collect())
}

/// `interfaces.lock` as it is, and as every crate's interfaces make it: none when there are no
/// interfaces.
fn plan_interfaces(root: &Path) -> Result<(Option<String>, Option<String>), Box<dyn Error>> {
    let path = root.join(INTERFACES_FILE);
    let old = match fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let mut paths = Vec::new();
    let crates = root.join("crates");
    if crates.is_dir() {
        collect_rust_files(&crates, &mut paths)?;
    }
    paths.sort();
    let mut texts = Vec::new();
    for file in &paths {
        let text = fs::read_to_string(file)?;
        if text.contains("interface(") {
            texts.push((relative(root, file), text));
        }
    }
    let sources: Vec<Source> = texts
        .iter()
        .map(|(path, text)| Source { path, text })
        .collect();
    let lock = Lock::parse(old.as_deref().unwrap_or_default())
        .map_err(|error| vec![error])
        .and_then(|old| update_interfaces(&interfaces_in(&sources)?, &old))
        .map_err(|errors| {
            format!(
                "interfaces changed in ways {INTERFACES_FILE} refuses:\n{}",
                errors.join("\n")
            )
        })?;
    Ok((
        old,
        (!lock.types.is_empty()).then(|| lock.to_interfaces_text()),
    ))
}

/// `interfaces.lock`, if it is not what the source makes it.
pub(crate) fn interfaces_stale(root: &Path) -> Result<Option<String>, Box<dyn Error>> {
    let (old, new) = plan_interfaces(root)?;
    Ok((old != new).then(|| format!("interfaces lockfile: {INTERFACES_FILE}")))
}

/// Rewrites `interfaces.lock` from every crate's interfaces, or removes it when there are none.
pub(crate) fn write_interfaces(root: &Path) -> Result<(), Box<dyn Error>> {
    let path = root.join(INTERFACES_FILE);
    match plan_interfaces(root)? {
        (old, Some(new)) if old.as_ref() != Some(&new) => fs::write(&path, new)?,
        (Some(_), None) => fs::remove_file(&path)?,
        _ => {}
    }
    Ok(())
}

/// The lockfiles that are not what the source makes them.
pub(crate) fn stale(root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(plan(root)?
        .into_iter()
        .filter(|planned| planned.old != planned.new)
        .map(|planned| format!("schema lockfile: {}", relative(root, &planned.path)))
        .collect())
}

/// Rewrites every lockfile the source changed, and removes those of crates with no `Schema`
/// types left.
pub(crate) fn write(root: &Path) -> Result<(), Box<dyn Error>> {
    for planned in plan(root)? {
        match (&planned.old, &planned.new) {
            (old, Some(new)) if old.as_ref() != Some(new) => fs::write(&planned.path, new)?,
            (Some(_), None) => fs::remove_file(&planned.path)?,
            _ => {}
        }
    }
    Ok(())
}
