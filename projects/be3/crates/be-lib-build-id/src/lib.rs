use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub const FILE: &str = "build-info.json";

/// What be-host-recorder writes in each file of reports, so what every be-host that can record holds
/// and no deployed one does: a deploy refuses one that does.
pub const RECORDER: &str = "made by be-host-recorder, which no deployed be-host holds";

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Metadata {
    pub id: String,
    /// `be-host` in a deployed build, whose deploy target names it (build_info in
    /// projects/be3/crates/be-tool-local/BUCK), and `be-host-dev` in every other.
    #[serde(default = "development_program")]
    pub program_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_server: Option<DefaultServer>,
    /// Where a deployed build's `be` is, per Linux architecture, which `./scripts/deploy`
    /// writes once it has uploaded them: a terminal host the host installs on a machine of an
    /// app's (projects/be3/guides/terminal.md) must be of the same build. Empty in other builds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminal_hosts: Vec<TerminalHostBinary>,
    /// Where a deployed build's apps are and the SHA-256 of the list of their hashes, which
    /// `./scripts/deploy` writes beside every executable it ships, `be`'s too: `be` downloads
    /// the app whose host component it runs from there and trusts what this names, as be-host
    /// trusts the apps it ships with (projects/be3/guides/apps/runtime.md, "Headless"). None in other builds,
    /// which read the apps staged beside them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps: Option<ReleaseApps>,
    /// The page a deployed build's downloads are on, those of the newest build once another is
    /// deployed, which an app whose server runs that one opens to update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<String>,
}

/// A deployed build's apps: the URL of the directory they are staged in (the web bundle's,
/// without a trailing slash) and the SHA-256 in lower-case hex of its `hashes.json`, which
/// lists every file's.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct ReleaseApps {
    pub url: String,
    pub sha256: String,
}

/// A deployed `be` for one architecture: `x86_64` or `arm64`, its URL and its SHA-256 in
/// lower-case hex.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct TerminalHostBinary {
    pub arch: String,
    pub url: String,
    pub sha256: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq)]
pub struct DefaultServer {
    pub name: String,
    pub api_url: String,
    pub auth_url: String,
    pub gateway_required: bool,
}

fn development_program() -> String {
    "be-host-dev".to_owned()
}

impl Metadata {
    pub fn parse(json: &str) -> Result<Self, String> {
        let info: Self = serde_json::from_str(json)
            .map_err(|error| format!("invalid build metadata: {error}"))?;
        if info.id.trim().is_empty() || info.id == "unknown" || info.program_id.trim().is_empty() {
            return Err("the build metadata has no build or program identity".to_owned());
        }
        Ok(info)
    }

    /// The deployed `be` for a Linux machine of `arch`, if this build was deployed with one.
    pub fn terminal_host(&self, arch: &str) -> Option<&TerminalHostBinary> {
        self.terminal_hosts
            .iter()
            .find(|binary| binary.arch == arch)
    }

    /// This metadata as the `build-info.json` of a `be` of the same build: what names the
    /// build and its apps, without the deployment's own `be`s.
    pub fn for_be(&self) -> String {
        let mut metadata = self.clone();
        metadata.terminal_hosts.clear();
        let mut json = serde_json::to_string(&metadata).unwrap_or_default();
        json.push('\n');
        json
    }
}

/// The Linux architectures a terminal host is built for, as the host names them, with the
/// target triple each `be` is built for.
pub const TERMINAL_HOST_ARCHES: [(&str, &str); 2] = [
    ("x86_64", "x86_64-unknown-linux-gnu"),
    ("arm64", "aarch64-unknown-linux-gnu"),
];

/// The build, once installed or read from beside the executable. A read that failed is not
/// kept: a program (or a test) that installs its build after something asked too early has it.
static CURRENT: OnceLock<Metadata> = OnceLock::new();

pub fn metadata() -> Result<&'static Metadata, String> {
    if let Some(metadata) = CURRENT.get() {
        return Ok(metadata);
    }
    let read = beside_executable()?;
    Ok(CURRENT.get_or_init(|| read))
}

pub fn current() -> Result<&'static str, String> {
    metadata().map(|info| info.id.as_str())
}

pub fn install(id: &str) {
    let _ = CURRENT.set(Metadata {
        id: id.to_owned(),
        program_id: development_program(),
        default_server: None,
        terminal_hosts: Vec::new(),
        apps: None,
        downloads: None,
    });
}

pub fn install_metadata(json: &str) -> Result<(), String> {
    let info = Metadata::parse(json)?;
    let _ = CURRENT.set(info);
    Ok(())
}

pub fn install_from(path: &Path) -> Result<(), String> {
    let json = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    install_metadata(&json)
}

pub fn compatible(ours: &str, theirs: &str) -> bool {
    ours == theirs
}

/// The directories a program finds its bundle's files in, nearest first: those of `BE_BUNDLE`
/// (a path list, as `PATH` is) when it is set, else the one its executable is in. A test's host
/// uses the list to stage only the apps it names in one directory and every library in
/// another that all the tests share, beside a `be-host` they all share.
pub fn bundle_directories() -> Result<Vec<PathBuf>, String> {
    if let Some(list) = std::env::var_os("BE_BUNDLE").filter(|list| !list.is_empty()) {
        return Ok(std::env::split_paths(&list).collect());
    }
    let executable = std::env::current_exe()
        .map_err(|error| format!("cannot find this program's own path: {error}"))?;
    let directory = executable
        .parent()
        .ok_or("the executable is in no directory")?;
    Ok(vec![directory.to_path_buf()])
}

/// The path of `file` in the first of `bundle_directories` that has it, or in the first when none
/// does, which is the one whose error says where it looked.
pub fn bundle_file(file: &str) -> Result<PathBuf, String> {
    find_in(&bundle_directories()?, file)
}

fn find_in(directories: &[PathBuf], file: &str) -> Result<PathBuf, String> {
    let first = directories.first().ok_or("BE_BUNDLE names no directory")?;
    Ok(directories
        .iter()
        .map(|directory| directory.join(file))
        .find(|path| path.exists())
        .unwrap_or_else(|| first.join(file)))
}

fn beside_executable() -> Result<Metadata, String> {
    let path = bundle_file(FILE)?;
    let json = std::fs::read_to_string(&path).map_err(|error| {
        format!(
            "cannot read {}: {error}; run this program from its bundle",
            path.display()
        )
    })?;
    Metadata::parse(&json)
}

/// Where a deployment's mirror says what the build its server runs can be downloaded as: a
/// [`Downloads`], which `./scripts/deploy` writes as it writes the page of them.
pub const LIVE_DOWNLOADS: &str = "live/downloads.json";

/// The files the Android launcher installs, by their [`Download::name`].
pub const APP_APK: &str = "be-host-android.apk";
pub const LAUNCHER_APK: &str = "be-launcher-android.apk";

/// The downloads of a deployed build.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct Downloads {
    pub build: String,
    pub files: Vec<Download>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct Download {
    pub name: String,
    pub size: u64,
    /// In lower-case hex.
    pub sha256: String,
}

/// The directory on the mirror that holds the downloads of `build`, each by its name.
pub fn downloads_directory(build: &str) -> String {
    format!("data/{build}/app")
}

#[cfg(test)]
mod tests;
