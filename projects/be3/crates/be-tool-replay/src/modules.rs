use std::{
    cell::OnceCell,
    collections::HashMap,
    io::{Cursor, Read as _},
    path::{Path, PathBuf},
};

use be_tool_build_helper_protocol::{Manifest, PUBLIC, Product, file_url, manifest_url};
use be_wasm_dylink::identity;

/// Where modules once found are kept, by their SHA-256.
const KEPT: &str = "target/replays/modules";

/// The modules of one build of be-host, each found by its SHA-256.
pub struct Modules {
    /// The build's id, git's hash of its tree.
    id: String,
    /// The APKs and folders to look in first.
    given: Vec<PathBuf>,
    given_holds: OnceCell<HashMap<String, Vec<u8>>>,
    published: OnceCell<HashMap<String, Vec<u8>>>,
}

impl Modules {
    pub fn of(id: &str, given: Vec<PathBuf>) -> Self {
        Self {
            id: id.to_owned(),
            given,
            given_holds: OnceCell::new(),
            published: OnceCell::new(),
        }
    }

    /// The module whose SHA-256 is `sha256`: of the build given, one found before, or a published
    /// build's. Every file of a native build is published by its hash; an Android one only in its
    /// APK.
    pub fn find(&self, sha256: &str) -> Result<Vec<u8>, String> {
        if self.given_holds.get().is_none() {
            let mut holds = HashMap::new();
            for given in &self.given {
                holds.extend(held(given)?);
            }
            let _ = self.given_holds.set(holds);
        }
        if let Some(module) = self.given_holds.get().and_then(|held| held.get(sha256)) {
            return Ok(module.clone());
        }
        let kept = Path::new(KEPT).join(sha256);
        if let Ok(module) = std::fs::read(&kept)
            && identity(&module) == sha256
        {
            return Ok(module);
        }
        let module = match download(&file_url(PUBLIC, sha256))? {
            Some(module) if identity(&module) == sha256 => module,
            _ => {
                if self.published.get().is_none() {
                    let _ = self.published.set(self.apk()?);
                }
                let held = self.published.get().and_then(|held| held.get(sha256));
                held.cloned().ok_or_else(|| {
                    format!(
                        "no build has the module {sha256}: name the one the report is of, {}, with \
                         --build",
                        self.id
                    )
                })?
            }
        };
        let done = std::fs::create_dir_all(KEPT).and_then(|()| std::fs::write(&kept, &module));
        done.map_err(|why| format!("{}: {why}", kept.display()))?;
        Ok(module)
    }

    /// The modules of the APK published of a commit whose tree the build is of; none where there is
    /// none.
    fn apk(&self) -> Result<HashMap<String, Vec<u8>>, String> {
        let commits = be_lib_git::git(&["log", "--all", "--format=%H %T"]).unwrap_or_default();
        let of_tree = commits
            .lines()
            .filter_map(|line| line.split_once(' ').filter(|(_, tree)| *tree == self.id));
        for (commit, _) in of_tree {
            let url = manifest_url(PUBLIC, &Product::Android.name(), commit);
            let Some(manifest) = download(&url)? else {
                continue;
            };
            let manifest: Manifest =
                serde_json::from_slice(&manifest).map_err(|why| format!("{url}: {why}"))?;
            for file in manifest.files {
                if let Some(apk) = download(&file_url(PUBLIC, &file.sha256))? {
                    return zipped(apk);
                }
            }
        }
        Ok(HashMap::new())
    }
}

/// The modules of the build at `path`, an APK or a folder.
fn held(path: &Path) -> Result<HashMap<String, Vec<u8>>, String> {
    let told = |path: &Path, why: std::io::Error| format!("{}: {why}", path.display());
    if path.is_file() {
        return zipped(std::fs::read(path).map_err(|why| told(path, why))?);
    }
    let (mut held, mut directories) = (HashMap::new(), vec![path.to_owned()]);
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).map_err(|why| told(&directory, why))? {
            let path = entry.map_err(|why| told(&directory, why))?.path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|kind| kind == "wasm") {
                let module = std::fs::read(&path).map_err(|why| told(&path, why))?;
                held.insert(identity(&module), module);
            }
        }
    }
    Ok(held)
}

fn zipped(apk: Vec<u8>) -> Result<HashMap<String, Vec<u8>>, String> {
    let unreadable = |why: &dyn std::fmt::Display| format!("the APK is unreadable: {why}");
    let mut apk = zip::ZipArchive::new(Cursor::new(apk)).map_err(|why| unreadable(&why))?;
    let mut held = HashMap::new();
    for index in 0..apk.len() {
        let mut file = apk.by_index(index).map_err(|why| unreadable(&why))?;
        if file.name().ends_with(".wasm") {
            let mut module = Vec::new();
            file.read_to_end(&mut module)
                .map_err(|why| unreadable(&why))?;
            held.insert(identity(&module), module);
        }
    }
    Ok(held)
}

/// What is at `url`, or none if nothing is.
fn download(url: &str) -> Result<Option<Vec<u8>>, String> {
    let output = std::process::Command::new("curl")
        .args(["--silent", "--show-error", "--location", "--compressed"])
        .args(["--write-out", "%{stderr}%{http_code}", url])
        .output()
        .map_err(|why| format!("could not run curl: {why}"))?;
    let said = String::from_utf8_lossy(&output.stderr);
    match said.trim() {
        "200" => Ok(Some(output.stdout)),
        "404" => Ok(None),
        said => Err(format!("{url}: {said}")),
    }
}
