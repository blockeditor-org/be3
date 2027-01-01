//! Lays out a program as it runs (projects/be3/buck/program/defs.bzl's program): the
//! executable under cargo's name, each --file beside it as it is, and each
//! app's module under the name its manifest gives it, and --data,
//! the app's read-only data (app_data), under data/<id>/, and --worker, each of
//! the worker modules its manifest names under "workers", under workers/<id>/.
//! Each --module is a module that is no app, such as the root, beside them by its own name.
//! Each --library is a library the modules are linked against
//! (projects/be3/guides/app_libraries.md), staged as lib-<its SHA-256>.wasm, which is the
//! name a module finds it by. --index
//! writes apps.json, each app's manifest, which whatever runs the apps
//! finds them through (be-sdk-manifest's `staged`). library-imports.txt lists what the modules
//! staged import, which their libraries are trimmed to as they load.
//! For the web bundle, --tree stages what wasm-bindgen wrote. --app-type,
//! after an app's MANIFEST=MODULE, stages that app's type module
//! (projects/be3/guides/type_modules.md) under the name its manifest's block_types give
//! it, and --commands its commands (projects/be3/guides/adding_an_app.md, Commands) under the
//! name its manifest gives them. With an
//! executable, program-files.txt lists every file staged, which is what
//! --install-login-session installs.
//!
//! The arguments are read in order: a --data, --app-type, --commands or --worker belongs to
//! the app named just before it, and an app staged with its module is staged
//! with every worker its manifest names. A MANIFEST= with no module stages the manifest alone, for
//! a program that reads the app's manifest and type module but never runs it (`be`
//! for the apps it hosts no component of).
//!
//! The stage writes only what it makes itself into OUT (apps.json,
//! library-imports.txt and program-files.txt) and, at LAYOUT, every path of the program
//! with what it is: one of those, or a file an argument gave (its index among
//! the arguments, which of the two files a MANIFEST=MODULE is, and its path
//! within a --tree or --data directory). The rule then lays the program out
//! from that, linking each file rather than copying it. It reads only the
//! manifests, modules, libraries and directories, so an executable or a
//! --file may be given by its file name alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

use be_lib_sha256::sha256_read;
use be_sdk_manifest::staged::{INDEX, StagedApp, data_path, worker_path};
use be_wasm_dylink::LIBRARY_IMPORTS;

const USAGE: &str = "usage: stage OUT LAYOUT [--executable=EXECUTABLE=NAME] [--file=FILE]... [--tree=DIR]... \
[--index] [--module=MODULE]... [--library=MODULE]... (MANIFEST=[MODULE] [--data=DIR] [--app-type=MODULE] [--commands=MODULE] [--worker=MODULE]...)...";

/// What one path in the program is.
#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    /// A file an argument gave: the `argument`th, the `part`th of its files
    /// (a MANIFEST=MODULE has two), at `within` inside it if it is a directory.
    Input {
        argument: usize,
        part: usize,
        within: String,
    },
    /// A file the stage writes itself.
    Write(Vec<u8>),
}

/// Every path in the program, relative to it, in byte order.
pub type Layout = BTreeMap<String, Entry>;

pub fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let [out, layout_path, arguments @ ..] = arguments else {
        return Err(USAGE.into());
    };
    let layout = layout(arguments)?;
    write(Path::new(out), &layout)?;
    std::fs::write(layout_path, describe(&layout))
        .map_err(|error| format!("{layout_path}: {error}"))?;
    Ok(ExitCode::SUCCESS)
}

/// The program the arguments describe.
pub fn layout(arguments: &[String]) -> Result<Layout, String> {
    let mut layout = Layout::new();
    let mut index = false;
    let mut executable = false;
    let mut apps: Vec<StagedApp> = Vec::new();
    let mut imported = BTreeSet::new();
    let mut runs = false;
    // The app the next --data, --app-type or --commands belongs to: its manifest and id.
    let mut app: Option<(String, serde_json::Value, String)> = None;
    // The workers the app named just before must still be staged with: its manifest's, if it was
    // staged with its module.
    let mut unstaged: Vec<String> = Vec::new();
    for (position, argument) in arguments.iter().enumerate() {
        let input = |part: usize| Entry::Input {
            argument: position,
            part,
            within: String::new(),
        };
        let (flag, value) = match argument.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, value),
            _ => (argument.as_str(), ""),
        };
        match flag {
            "--executable" => {
                let (_, name) = value
                    .split_once('=')
                    .ok_or_else(|| format!("{argument} is not --executable=EXECUTABLE=NAME"))?;
                layout.insert(name.to_owned(), input(0));
                executable = true;
            }
            "--file" => {
                layout.insert(file_name(value)?, input(0));
            }
            "--tree" => tree(Path::new(value), position, "", "", &mut layout)?,
            "--index" => index = true,
            "--module" => {
                runs = true;
                imported.extend(imported_names(value)?);
                layout.insert(file_name(value)?, input(0));
            }
            "--library" => {
                layout.insert(format!("lib-{}.wasm", sha256(value)?), input(0));
            }
            "--app-type" => {
                let (path, manifest, _) = app
                    .as_ref()
                    .ok_or_else(|| format!("{argument} follows no app"))?;
                let named = type_module(path, manifest)?;
                if file_name(value)? != named {
                    return Err(format!(
                        "{path} names {named} as its type module, but its type module is {value}"
                    ));
                }
                layout.insert(named, input(0));
            }
            "--commands" => {
                let (path, manifest, _) = app
                    .as_ref()
                    .ok_or_else(|| format!("{argument} follows no app"))?;
                let named = manifest["commands"]["module"]
                    .as_str()
                    .ok_or_else(|| format!("{path} names no commands"))?;
                if file_name(value)? != named {
                    return Err(format!(
                        "{path} names {named} as its commands, but its commands are {value}"
                    ));
                }
                runs = true;
                imported.extend(imported_names(value)?);
                layout.insert(named.to_owned(), input(0));
            }
            "--worker" => {
                let (path, _, id) = app
                    .as_ref()
                    .ok_or_else(|| format!("{argument} follows no app"))?;
                let name = file_name(value)?;
                let Some(at) = unstaged.iter().position(|worker| *worker == name) else {
                    return Err(format!(
                        "{path} names no worker {name} it is still to be staged with"
                    ));
                };
                unstaged.remove(at);
                imported.extend(imported_names(value)?);
                layout.insert(worker_path(id, &name), input(0));
            }
            "--data" => {
                let (_, _, id) = app
                    .as_ref()
                    .ok_or_else(|| format!("{argument} follows no app"))?;
                let prefix = data_path(id, "");
                tree(Path::new(value), position, &prefix, "", &mut layout)?;
            }
            _ if flag.starts_with("--") => {
                return Err(format!("unknown argument {argument}\n{USAGE}"));
            }
            _ => {
                let (path, module) = argument
                    .split_once('=')
                    .ok_or_else(|| format!("{argument} is not MANIFEST=MODULE\n{USAGE}"))?;
                staged_with_workers(app.as_ref(), &unstaged)?;
                let manifest = crate::json(path)?;
                let id = string(path, &manifest, "id")?;
                if apps.iter().any(|staged| staged.id == id) {
                    return Err(format!(
                        "{path} has the id {id}, as another app staged does"
                    ));
                }
                let entry_point = string(path, &manifest, "entry_point")?;
                if !module.is_empty() && file_name(module)? != entry_point {
                    return Err(format!(
                        "{path} names {entry_point} as its entry point, but its module is {module}"
                    ));
                }
                apps.push(StagedApp {
                    id: id.clone(),
                    manifest: String::from_utf8(read(path)?)
                        .map_err(|error| format!("{path}: {error}"))?,
                });
                if !module.is_empty() {
                    runs = true;
                    imported.extend(imported_names(module)?);
                    // At the root, beside app.js and the libraries, as the entry point equals a
                    // file name (checked above): the web's app.js links a module against the
                    // libraries beside itself, not beside the module, which suits a worker under
                    // workers/<id>/ too.
                    layout.insert(entry_point, input(1));
                    unstaged = workers(path, &manifest)?;
                }
                app = Some((path.to_owned(), manifest, id));
            }
        }
    }
    staged_with_workers(app.as_ref(), &unstaged)?;
    if index {
        let index = serde_json::to_vec(&apps).map_err(|error| error.to_string())?;
        layout.insert(INDEX.into(), Entry::Write(index));
    }
    if runs {
        let names: String = imported.iter().map(|name| format!("{name}\n")).collect();
        layout.insert(LIBRARY_IMPORTS.into(), Entry::Write(names.into_bytes()));
    }
    if executable {
        layout.remove(PROGRAM_FILES);
        let list: String = layout.keys().map(|path| format!("{path}\n")).collect();
        layout.insert(PROGRAM_FILES.into(), Entry::Write(list.into_bytes()));
    }
    Ok(layout)
}

const PROGRAM_FILES: &str = "program-files.txt";

/// Writes the files the stage makes at `out`.
pub fn write(out: &Path, layout: &Layout) -> Result<(), String> {
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    std::fs::create_dir_all(out).map_err(|error| failed(out, error))?;
    for (path, entry) in layout {
        if let Entry::Write(contents) = entry {
            let to = out.join(path);
            std::fs::write(&to, contents).map_err(|error| failed(&to, error))?;
        }
    }
    Ok(())
}

/// The layout as the rule reads it: each path with `argument`, `part` and
/// `within` for a file an argument gave, or nothing more for one in OUT.
pub fn describe(layout: &Layout) -> String {
    let entries: Vec<serde_json::Value> = layout
        .iter()
        .map(|(path, entry)| match entry {
            Entry::Input {
                argument,
                part,
                within,
            } => serde_json::json!({
                "path": path,
                "argument": argument,
                "part": part,
                "within": within,
            }),
            Entry::Write(_) => serde_json::json!({ "path": path }),
        })
        .collect();
    serde_json::Value::Array(entries).to_string()
}

/// Every file under `dir`, the `argument`th argument, under `prefix` in the
/// program; `within` is where `dir` is inside the argument's directory.
fn tree(
    dir: &Path,
    argument: usize,
    prefix: &str,
    within: &str,
    layout: &mut Layout,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|error| format!("{}: {error}", dir.display()))?
            .path();
        let name = format!("{within}{}", file_name(&path.to_string_lossy())?);
        if path.is_dir() {
            tree(&path, argument, prefix, &format!("{name}/"), layout)?;
        } else {
            layout.insert(
                format!("{prefix}{name}"),
                Entry::Input {
                    argument,
                    part: 0,
                    within: name,
                },
            );
        }
    }
    Ok(())
}

fn file_name(path: &str) -> Result<String, String> {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| format!("{path} has no file name"))
}

fn string(path: &str, manifest: &serde_json::Value, key: &str) -> Result<String, String> {
    manifest[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{path} has no \"{key}\""))
}

/// The worker modules the manifest names under "workers".
fn workers(path: &str, manifest: &serde_json::Value) -> Result<Vec<String>, String> {
    manifest["workers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|worker| {
            worker
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{path} names a worker that is not a string"))
        })
        .collect()
}

/// Fails if the app named last was staged with its module but without a worker its manifest names.
fn staged_with_workers(
    app: Option<&(String, serde_json::Value, String)>,
    unstaged: &[String],
) -> Result<(), String> {
    match (app, unstaged) {
        (Some((path, _, _)), [worker, ..]) => Err(format!(
            "{path} names {worker} as a worker, but it was staged without it"
        )),
        _ => Ok(()),
    }
}

/// The module every block type of the manifest names.
fn type_module(path: &str, manifest: &serde_json::Value) -> Result<String, String> {
    let mut named = None;
    for block_type in manifest["block_types"]
        .as_object()
        .into_iter()
        .flat_map(|types| types.values())
    {
        if let Some(module) = block_type["module"].as_str() {
            if named.is_some_and(|named| named != module) {
                return Err(format!("{path}'s block types name more than one module"));
            }
            named = Some(module);
        }
    }
    named
        .map(str::to_owned)
        .ok_or_else(|| format!("{path} names no type module"))
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{path}: {error}"))
}

fn imported_names(path: &str) -> Result<Vec<String>, String> {
    be_wasm_dylink::imported_names(&read(path)?).map_err(|error| format!("{path}: {error}"))
}

fn sha256(path: &str) -> Result<String, String> {
    let (sha256, _) = std::fs::File::open(path)
        .and_then(sha256_read)
        .map_err(|error| format!("{path}: {error}"))?;
    Ok(sha256)
}
