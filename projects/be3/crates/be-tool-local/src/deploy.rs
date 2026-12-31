use beui_html::elements as html;
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use be_lib_build_id::{
    APP_APK, Download, Downloads, LAUNCHER_APK, LIVE_DOWNLOADS, downloads_directory,
};
use be_lib_sha256::sha256;
use be_tool_storage::{Body, Put, Storage};

const USAGE: &str = "\
usage: ./scripts/deploy //projects/be3/crates/be-tool-local:deploy[-without-android|-without-downloads]
                        [-c be3.android_id=ID] [-c be3.android_label=LABEL]
                        [--dry-run] [--allow-dirty] [--skip-server] [--skip-be] [--skip-web]

Builds be-server, the web bundle, be and the app for every platform in
release, uploads each be and each of the app's downloads to the mirror, swaps
the server on the VPS, configured as the commit says, and publishes the web bundle through Bunny, points the mirror's download page at
the new build, and points live/be-release on the mirror at the uploaded be,
which ./projects/be3/scripts/be downloads. index.html and live/ are the mirror's only
mutable files. --skip-be needs --skip-server, since the server refuses a be
from another build.

The downloads are the app with its apps for Linux, macOS and Windows on
x86_64 and arm64 and the web bundle, each zipped, and two APKs signed with the
release keystore: the app's, under the id and label be3.android_id and
be3.android_label give (com.be3.host and be-host), so it installs beside CI's
com.be3.host.ci, and the launcher's (com.be3.launcher), which installs and
updates both. They go to data/BUILD/app/ beside a page linking them, and once
the server runs the build, live/downloads.html is that unlinked page and
live/downloads.json names the same files for the launcher. Neither is
read back from the mirror, whose CDN may hold the last one for a few seconds.

  --dry-run      print what it would do, uploading and changing nothing
  --allow-dirty  deploy a working tree that differs from its commit
  --skip-server  upload versioned artifacts without changing the server or live pages
  --skip-be      leave be as it is
  --skip-web     leave the web bundle as it is

:deploy-without-downloads builds and uploads none of the app's downloads (it passes
--skip-downloads), and :deploy-without-android every download but the APKs, which needs no
keystore.

./scripts/deploy asks at a terminal for any key it lacks and saves it in
~/.config/be3: the storage zone's password (be-app-storage-key) and the release
keystore (android-release-keystore.base64), which it can make anew.

Environment:
  BUNNY_STORAGE_KEY   the storage zone's password (be-app zone password for deployment artifacts)
  BE3_DEPLOY_STORAGE  where be and the downloads go (https://la.storage.bunnycdn.com/be-app)
  BE3_DEPLOY_MIRROR   where it is read back from (https://be3.pfg.pw)
  BE3_DEPLOY_HOST     the server, for ssh and scp (root@api.be3.pfg.pw)
  BE3_DEPLOY_DIR      the directory there that holds be-server (/srv/be-server)
  BE3_DEPLOY_UNITS    the unit stopped around the swap (be-server)
  Web files are uploaded under data/BUILD/web/; /index.html selects the live build.";

/// The mirror's mutable file naming the build whose `be` `./projects/be3/scripts/be` downloads
/// (projects/monorepo/crates/be-tool-bootstrap/src/be.rs reads it), the build the server runs.
const BE_RELEASE: &str = "live/be-release";

/// The mirror's mutable page of the app's downloads, of the build the server runs.
const DOWNLOADS: &str = "live/downloads.html";

/// The servers' configurations (projects/monorepo/guides/servers.md).
const CONFIGURATIONS: &str = "projects/monorepo/servers";

/// Where the server listens on its own machine (projects/monorepo/servers/api/default.nix).
const SERVER_ADDRESS: &str = "http://127.0.0.1:9090/";

struct Options {
    apk_metadata: PathBuf,
    repository: PathBuf,
    server: PathBuf,
    be: Vec<(String, PathBuf)>,
    dry_run: bool,
    allow_dirty: bool,
    skip_server: bool,
    skip_be: bool,
    web: Option<PathBuf>,
    skip_web: bool,
    downloads: Vec<(String, PathBuf)>,
    skip_downloads: bool,
}

pub fn main(arguments: Vec<String>) -> ExitCode {
    match parse(arguments.into_iter()).and_then(|mut options| run(&mut options)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("deploy: {message}");
            ExitCode::FAILURE
        }
    }
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        apk_metadata: PathBuf::new(),
        repository: PathBuf::new(),
        server: PathBuf::new(),
        be: Vec::new(),
        dry_run: false,
        allow_dirty: false,
        skip_server: false,
        skip_be: false,
        web: None,
        skip_web: false,
        downloads: Vec::new(),
        skip_downloads: false,
    };
    while let Some(argument) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{argument} needs a value"))
        };
        match argument.as_str() {
            "--apk-metadata" => options.apk_metadata = value()?.into(),
            "--repository" => options.repository = PathBuf::from(value()?),
            "--server" => options.server = PathBuf::from(value()?),
            "--be" => {
                let given = value()?;
                let (triple, path) = given
                    .split_once('=')
                    .ok_or_else(|| format!("--be takes TRIPLE=DIR, not {given}"))?;
                options.be.push((triple.to_owned(), PathBuf::from(path)));
            }
            "--dry-run" => options.dry_run = true,
            "--allow-dirty" => options.allow_dirty = true,
            "--skip-server" => options.skip_server = true,
            "--skip-be" => options.skip_be = true,
            "--web" => options.web = Some(PathBuf::from(value()?)),
            "--skip-web" => options.skip_web = true,
            "--download" => {
                let given = value()?;
                let (platform, path) = given
                    .split_once('=')
                    .ok_or_else(|| format!("--download takes PLATFORM=FILE, not {given}"))?;
                options
                    .downloads
                    .push((platform.to_owned(), PathBuf::from(path)));
            }
            "--skip-downloads" => options.skip_downloads = true,
            "--help" | "-h" => return Err(USAGE.to_owned()),
            other => return Err(format!("unknown argument {other}\n\n{USAGE}")),
        }
    }
    if options.repository.as_os_str().is_empty() || options.server.as_os_str().is_empty() {
        return Err(format!("run this through ./scripts/deploy\n\n{USAGE}"));
    }
    if options.skip_be && !options.skip_server {
        return Err(format!(
            "--skip-be needs --skip-server: the server refuses a be from another build, so swapping \
             it without uploading this build's be would leave {BE_RELEASE} naming a be it refuses"
        ));
    }
    Ok(options)
}

fn secret(variable: &str, name: &str, description: &str) -> Result<String, String> {
    be_lib_prompt::Saved {
        variable,
        name,
        what: description,
        checkout: None,
    }
    .require(&format!(
        "./scripts/deploy needs {description} (projects/be3/guides/hosting.md)."
    ))
}

fn setting(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

fn run(options: &mut Options) -> Result<(), String> {
    let mut build = None;
    for (triple, bundle) in &options.be {
        let id = read_build(&bundle.join("build-info.json"))?;
        if build.as_ref().is_some_and(|build| *build != id) {
            return Err(format!("be for {triple} is build {id}, unlike the others"));
        }
        build = Some(id);
    }
    let build = build.ok_or("no be bundle was built")?;
    if !options.allow_dirty && build != head_tree(&options.repository)? {
        return Err(format!(
            "this is build {build}: the working tree differs from its commit, so nobody could \
             build it again. Commit first, or pass --allow-dirty"
        ));
    }
    println!("deploying build {build}");
    let storage = setting(
        "BE3_DEPLOY_STORAGE",
        "https://la.storage.bunnycdn.com/be-app",
    );
    let mirror = setting("BE3_DEPLOY_MIRROR", "https://be3.pfg.pw");
    let web = options.web.clone().filter(|_| !options.skip_web);
    let release = Release {
        terminal_hosts: terminal_hosts(&options.be, &build, &mirror)?,
        apps: web
            .as_deref()
            .map(|web| release_apps(web, &build, &mirror))
            .transpose()?,
        downloads: Some(format!("{mirror}/{DOWNLOADS}")),
    };
    if !options.skip_downloads && !options.dry_run {
        sign_apks(options, &build, &release)?;
    }

    let needs_storage = !options.dry_run
        && (!options.skip_be
            || !options.skip_downloads
            || !options.skip_web
            || !options.skip_server);
    let key = if needs_storage {
        secret(
            "BUNNY_STORAGE_KEY",
            "be-app-storage-key",
            "the Bunny storage zone's password",
        )?
    } else {
        String::new()
    };
    let web = web.as_ref();
    if let Some(web) = web {
        let id = read_build(&web.join("build-info.json"))?;
        if id != build {
            return Err(format!("the web bundle is build {id}, not {build}"));
        }
    }
    let web_entry = web.map(|_| web_entry_point(&build));
    let client = Storage::new(Some(key));
    let store = Store {
        options,
        client: &client,
        zone: &storage,
        mirror: &mirror,
    };

    if !options.skip_be {
        for (triple, bundle) in &options.be {
            let directory = format!("data/{build}/be-{triple}");
            for name in ["be", be_lib_build_id::FILE] {
                let bytes = std::fs::read(bundle.join(name)).map_err(|error| {
                    format!("cannot read {}: {error}", bundle.join(name).display())
                })?;
                // `be` greets the server with its build and finds its apps through this.
                let bytes = if name == be_lib_build_id::FILE {
                    with_release(
                        &bytes,
                        &Release {
                            terminal_hosts: Vec::new(),
                            apps: release.apps.clone(),
                            downloads: None,
                        },
                    )?
                } else {
                    bytes
                };
                store.put(
                    &bundle.join(name).display().to_string(),
                    &format!("{directory}/{name}"),
                    &bytes,
                    "application/octet-stream",
                    true,
                )?;
            }
        }
    }

    let mut page = None;
    let mut deployed = Vec::new();
    if !options.skip_downloads && !options.downloads.is_empty() {
        let directory = downloads_directory(&build);
        let mut listed = Vec::new();
        for (platform, file) in &options.downloads {
            let apk = apk_name(platform);
            if let Some(apk) = apk
                && options.dry_run
            {
                println!("would finalize and sign the Android template locally, then upload {apk}");
                continue;
            }
            let name = apk.map_or_else(|| format!("be-host-{platform}.zip"), str::to_owned);
            let bytes = std::fs::read(file)
                .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
            without_recorder(&bytes).map_err(|why| format!("{}: {why}", file.display()))?;
            let bytes = match apk {
                Some(_) => bytes,
                None => archive_with_release(&bytes, &release)?,
            };
            let sha256 = store.put(
                &file.display().to_string(),
                &format!("{directory}/{name}"),
                &bytes,
                "application/octet-stream",
                true,
            )?;
            listed.push((
                label(platform),
                Download {
                    name,
                    size: bytes.len() as u64,
                    sha256,
                },
            ));
        }
        store.put(
            "the download page",
            &format!("{directory}/index.html"),
            download_page(&build, &listed, "").as_bytes(),
            "text/html; charset=utf-8",
            true,
        )?;
        page = Some(download_page(&build, &listed, &format!("/{directory}/")));
        deployed = listed.into_iter().map(|(_, download)| download).collect();
    }

    if let Some(web) = web {
        upload_web(&store, web, web, &format!("data/{build}/web"))?;
    }
    if !options.skip_server {
        let bytes = std::fs::read(&options.server)
            .map_err(|error| format!("cannot read server: {error}"))?;
        store.put(
            "be-server",
            &format!("data/{build}/server/be-server"),
            &bytes,
            "application/octet-stream",
            true,
        )?;
        store.put(
            "server build-info.json",
            &format!("data/{build}/server/build-info.json"),
            &std::fs::read(options.be[0].1.join(be_lib_build_id::FILE))
                .map_err(|error| format!("cannot read build metadata: {error}"))?,
            "application/json",
            true,
        )?;
    }

    if !options.skip_server {
        let host = setting("BE3_DEPLOY_HOST", "root@api.be3.pfg.pw");
        let directory = setting("BE3_DEPLOY_DIR", "/srv/be-server");
        let units = setting("BE3_DEPLOY_UNITS", "be-server");
        let build_id = options
            .be
            .first()
            .map(|(_, bundle)| bundle.join("build-info.json"))
            .ok_or("no build-info.json to send")?;
        let server = options.server.display().to_string();
        let build_id = build_id.display().to_string();
        shell(
            options,
            "scp",
            &[&server, &format!("{host}:{directory}/be-server.new")],
        )?;
        shell(
            options,
            "scp",
            &[
                &build_id,
                &format!("{host}:{directory}/build-info.json.new"),
            ],
        )?;
        let configurations = std::env::temp_dir().join(format!("be-servers-{build}.tar"));
        let configurations = configurations.display().to_string();
        let repository = options.repository.display().to_string();
        shell(
            options,
            "git",
            &[
                "-C",
                &repository,
                "archive",
                "--output",
                &configurations,
                "HEAD",
                CONFIGURATIONS,
            ],
        )?;
        shell(
            options,
            "scp",
            &[&configurations, &format!("{host}:{directory}/servers.tar")],
        )?;
        shell(options, "ssh", &[&host, &swap(&directory, &units)])?;
    }

    if let Some(launch) = web_entry.filter(|_| !options.skip_server) {
        store.put(
            "the web app entry point",
            "index.html",
            launch.as_bytes(),
            "text/html; charset=utf-8",
            false,
        )?;
    }

    // The launcher reads it, so a server without downloads has a list too, of none.
    if !options.skip_server {
        store.put(
            "the list of the latest downloads",
            LIVE_DOWNLOADS,
            &downloads_list(&build, deployed)?,
            "application/json",
            false,
        )?;
    }
    if page.is_some() && options.skip_server {
        println!(
            "the server still runs its last build, so {mirror}/{DOWNLOADS} still offers that one's \
             downloads; this build's are at {mirror}/{}/",
            downloads_directory(&build)
        );
    } else if let Some(page) = page {
        store.put(
            "the latest download page",
            DOWNLOADS,
            page.as_bytes(),
            "text/html; charset=utf-8",
            false,
        )?;
        println!("the downloads for build {build} are at {mirror}/{DOWNLOADS}");
    }

    if let Some(release) = be_release(options, &build) {
        store.put(
            "the release ./projects/be3/scripts/be downloads",
            BE_RELEASE,
            release.as_bytes(),
            "text/plain; charset=utf-8",
            false,
        )?;
    } else if !options.skip_be {
        println!(
            "the server still runs its last build, so {mirror}/{BE_RELEASE} still names that one's be"
        );
    }
    Ok(())
}

/// Where this build's `be` will be on the mirror for each Linux architecture, and its SHA-256,
/// which the app's bundles carry in their `build-info.json` (`terminal_hosts`) so a host can
/// install a terminal host of its own build (projects/be3/guides/terminal.md).
fn terminal_hosts(
    be: &[(String, PathBuf)],
    build: &str,
    mirror: &str,
) -> Result<Vec<be_lib_build_id::TerminalHostBinary>, String> {
    be.iter()
        .filter_map(|(triple, bundle)| {
            let (arch, _) = be_lib_build_id::TERMINAL_HOST_ARCHES
                .iter()
                .find(|(_, known)| known == triple)?;
            Some((*arch, triple, bundle))
        })
        .map(|(arch, triple, bundle)| {
            let path = bundle.join("be");
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            Ok(be_lib_build_id::TerminalHostBinary {
                arch: arch.to_owned(),
                url: format!("{mirror}/data/{build}/be-{triple}/be"),
                sha256: sha256(&bytes),
            })
        })
        .collect()
}

/// Where this build's `be`, apps and downloads are on the mirror, which `./scripts/deploy` writes into
/// every `build-info.json` it ships: a deployed executable trusts what its own download names.
struct Release {
    terminal_hosts: Vec<be_lib_build_id::TerminalHostBinary>,
    apps: Option<be_lib_build_id::ReleaseApps>,
    /// The page of the downloads, which the newest build's take the place of.
    downloads: Option<String>,
}

/// Where the web bundle `web` will be on the mirror, the apps `be` downloads a host app from,
/// and the SHA-256 of its `hashes.json`, which lists every file's
/// (projects/be3/guides/apps/runtime.md, "Headless"). Every file the list names must be in the bundle with
/// that hash, or a deployed `be` would refuse it.
fn release_apps(
    web: &Path,
    build: &str,
    mirror: &str,
) -> Result<be_lib_build_id::ReleaseApps, String> {
    let path = web.join("hashes.json");
    let listed =
        std::fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let hashes: std::collections::BTreeMap<String, String> = serde_json::from_slice(&listed)
        .map_err(|error| format!("{} does not read: {error}", path.display()))?;
    for (file, expected) in &hashes {
        let bytes = std::fs::read(web.join(file)).map_err(|error| {
            format!(
                "{} lists {file}, which the web bundle lacks: {error}",
                path.display()
            )
        })?;
        let found = sha256(&bytes);
        if found != *expected {
            return Err(format!(
                "{} lists {expected} for {file}, but the web bundle's has {found}",
                path.display()
            ));
        }
    }
    Ok(be_lib_build_id::ReleaseApps {
        url: format!("{mirror}/data/{build}/web"),
        sha256: sha256(&listed),
    })
}

/// A `build-info.json` naming where this build's `be`, apps and downloads are, keeping every other field.
fn with_release(json: &[u8], release: &Release) -> Result<Vec<u8>, String> {
    let mut metadata: serde_json::Value =
        serde_json::from_slice(json).map_err(|error| format!("invalid build metadata: {error}"))?;
    let object = metadata
        .as_object_mut()
        .ok_or("the build metadata is not a JSON object")?;
    if !release.terminal_hosts.is_empty() {
        object.insert(
            "terminal_hosts".to_owned(),
            serde_json::to_value(&release.terminal_hosts).map_err(|error| error.to_string())?,
        );
    }
    if let Some(apps) = &release.apps {
        object.insert(
            "apps".to_owned(),
            serde_json::to_value(apps).map_err(|error| error.to_string())?,
        );
    }
    if let Some(downloads) = &release.downloads {
        object.insert("downloads".to_owned(), downloads.as_str().into());
    }
    let mut written = serde_json::to_vec(&metadata).map_err(|error| error.to_string())?;
    written.push(b'\n');
    Ok(written)
}

/// Refuses an archive with a be-host that can record what its guests are given, or with the root
/// that shows such a host's reports.
fn without_recorder(archive: &[u8]) -> Result<(), String> {
    let told = |error: zip::result::ZipError| error.to_string();
    let mut read = zip::ZipArchive::new(std::io::Cursor::new(archive)).map_err(told)?;
    let marker = be_lib_build_id::RECORDER.as_bytes();
    for index in 0..read.len() {
        let mut entry = read.by_index(index).map_err(told)?;
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|error| format!("{}: {error}", entry.name()))?;
        if entry.name().ends_with("be_reports.wasm")
            || bytes.windows(marker.len()).any(|part| part == marker)
        {
            return Err(format!(
                "{} is of a be-host that records, which is never deployed: build :native-release",
                entry.name()
            ));
        }
    }
    Ok(())
}

/// A download's zip with every `build-info.json` in it naming where this build's `be` and apps
/// are; every other entry is copied as it is.
fn archive_with_release(archive: &[u8], release: &Release) -> Result<Vec<u8>, String> {
    use std::io::{Cursor, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    let mut read =
        ZipArchive::new(Cursor::new(archive)).map_err(|error| format!("a download: {error}"))?;
    let mut written = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..read.len() {
        let mut entry = read
            .by_index(index)
            .map_err(|error| format!("a download: {error}"))?;
        let name = entry.name().to_owned();
        let metadata =
            name == be_lib_build_id::FILE || name.ends_with(&format!("/{}", be_lib_build_id::FILE));
        if !metadata {
            drop(entry);
            let raw = read
                .by_index_raw(index)
                .map_err(|error| format!("a download: {error}"))?;
            written
                .raw_copy_file(raw)
                .map_err(|error| format!("a download: {error}"))?;
            continue;
        }
        let mut json = Vec::new();
        entry
            .read_to_end(&mut json)
            .map_err(|error| format!("{name}: {error}"))?;
        let permissions = entry.unix_mode().unwrap_or(0o644);
        drop(entry);
        written
            .start_file(
                name.as_str(),
                SimpleFileOptions::default().unix_permissions(permissions),
            )
            .map_err(|error| format!("{name}: {error}"))?;
        written
            .write_all(&with_release(&json, release)?)
            .map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(written
        .finish()
        .map_err(|error| format!("a download: {error}"))?
        .into_inner())
}

struct Store<'a> {
    options: &'a Options,
    client: &'a Storage,
    /// The storage zone's URL, which paths are under.
    zone: &'a str,
    mirror: &'a str,
}

impl Store<'_> {
    fn put(
        &self,
        what: &str,
        path: &str,
        bytes: &[u8],
        content_type: &str,
        read_back: bool,
    ) -> Result<String, String> {
        let sha256 = sha256(bytes);
        let target = format!("{}/{path}", self.zone);
        println!(
            "upload {what} ({} bytes, sha256 {sha256}) to {target}",
            bytes.len()
        );
        if self.options.dry_run {
            return Ok(sha256);
        }
        if !read_back {
            self.client
                .put(&target, Body::Bytes(bytes), &sha256, content_type)?;
            return Ok(sha256);
        }
        let put = self
            .client
            .put_if_absent(&target, Body::Bytes(bytes), &sha256, content_type)
            .map_err(|error| format!("{error}; build a new release"))?;
        if put == Put::Present {
            println!("  identical immutable artifact already exists");
        }
        let source = format!("{}/{path}", self.mirror);
        let read = download(self.client, &source, required_headers(path))?;
        if be_lib_sha256::sha256(&read) != sha256 {
            return Err(format!(
                "{source} is not what was uploaded to {target}; check \
                 BE3_DEPLOY_STORAGE and BE3_DEPLOY_MIRROR name the same place"
            ));
        }
        println!("  read back from {source}");
        Ok(sha256)
    }
}

/// What the APK of the download `platform` is called, if it is one: buck2 builds it unsigned, and
/// it is finalized and signed on this machine.
fn apk_name(platform: &str) -> Option<&'static str> {
    match platform {
        "android" => Some(APP_APK),
        "launcher-android" => Some(LAUNCHER_APK),
        _ => None,
    }
}

/// Puts the signed APKs in the place of the templates among the downloads. The app's says which
/// build it is. The launcher's says none, so that a deployment that did not change it uploads the
/// very file the last one did, by which an installed launcher knows that it is the newest.
fn sign_apks(options: &mut Options, build: &str, release: &Release) -> Result<(), String> {
    let directory = options.repository.join("target/deploy");
    for (platform, file) in &mut options.downloads {
        let Some(name) = apk_name(platform) else {
            continue;
        };
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("cannot make target/deploy: {error}"))?;
        let metadata = match name {
            APP_APK => {
                if read_build(&options.apk_metadata)? != build {
                    return Err("APK metadata and native bundles have different build ids".into());
                }
                let metadata = directory.join("build-info.json");
                let read = std::fs::read(&options.apk_metadata).map_err(|error| {
                    format!("cannot read {}: {error}", options.apk_metadata.display())
                })?;
                std::fs::write(&metadata, with_release(&read, release)?)
                    .map_err(|error| format!("cannot write {}: {error}", metadata.display()))?;
                Some(metadata)
            }
            _ => None,
        };
        let output = directory.join(name);
        let key = crate::apk_sign::release_key()?;
        crate::apk_sign::finalize(file, &output, &key, metadata.as_deref())?;
        *file = output;
    }
    Ok(())
}

/// What `live/downloads.json` becomes.
fn downloads_list(build: &str, files: Vec<Download>) -> Result<Vec<u8>, String> {
    let downloads = Downloads {
        build: build.to_owned(),
        files,
    };
    serde_json::to_vec(&downloads).map_err(|error| error.to_string())
}

fn label(platform: &str) -> &'static str {
    match platform {
        "linux-x86_64" => "Linux (x86_64)",
        "linux-arm64" => "Linux (arm64)",
        "macos-arm64" => "macOS (Apple silicon)",
        "macos-x86_64" => "macOS (Intel)",
        "windows-x86_64" => "Windows (x86_64)",
        "windows-arm64" => "Windows (arm64)",
        "android" => "Android",
        "launcher-android" => "Android launcher",
        "web" => "Web (to serve yourself)",
        _ => "Other",
    }
}

const DOWNLOAD_PAGE_STYLES: &str = "
html {
    color-scheme: light dark;
    font-family: system-ui, sans-serif;
}
body {
    max-width: 60rem;
    margin: 2rem auto;
    padding: 0 1rem;
}
code {
    font-size: .75rem;
    word-break: break-all;
}
table {
    border-collapse: collapse;
    width: 100%;
}
td, th {
    text-align: left;
    padding: .4rem .8rem .4rem 0;
    vertical-align: top;
}
";

fn download_page(build: &str, downloads: &[(&'static str, Download)], prefix: &str) -> String {
    use beui_html::{Children, Node, Stylesheet, render, view};
    render(|| {
        let rows: Children<Node> = downloads
            .iter()
            .map(|(label, download)| {
                view! {
                    <html::Tr>
                        <html::Td>{*label}</html::Td>
                        <html::Td>
                            <html::A href={format!("{prefix}{}", download.name)}>
                                {download.name.as_str()}
                            </html::A>
                        </html::Td>
                        <html::Td>
                            {format!("{:.1} MB", download.size as f64 / 1_000_000.0)}
                        </html::Td>
                        <html::Td>
                            <html::Code>{download.sha256.as_str()}</html::Code>
                        </html::Td>
                    </html::Tr>
                }
            })
            .collect();
        view! {
            <html::Html lang="en">
                <html::Head>
                    <html::Meta charset="utf-8" />
                    <html::Meta name="viewport" content="width=device-width, initial-scale=1" />
                    <html::Meta name="robots" content="noindex, nofollow" />
                    <html::Title>"be-host downloads"</html::Title>
                    <Stylesheet css={DOWNLOAD_PAGE_STYLES.to_string()} />
                </html::Head>
                <html::Body>
                    <html::H1>"be-host"</html::H1>
                    <html::P>
                        "Build "
                        <html::Code>{build}</html::Code>
                        ". A download connects only to a server running the same build."
                    </html::P>
                    <html::Table>
                        <html::Tr>
                            <html::Th>"Platform"</html::Th>
                            <html::Th>"Download"</html::Th>
                            <html::Th>"Size"</html::Th>
                            <html::Th>"SHA-256"</html::Th>
                        </html::Tr>
                        {rows}
                    </html::Table>
                    <html::P>
                        "Each zip holds the app in a folder of its own: run "
                        <html::Code>"be-host"</html::Code>
                        " ("
                        <html::Code>"be-host.exe"</html::Code>
                        " on Windows) inside it. The macOS builds are not signed, so macOS asks before opening them; "
                        <html::Code>"xattr -dr com.apple.quarantine be-host-macos-*"</html::Code>
                        " lets them open. The web bundle is also available to serve yourself. "
                        <html::A href="https://be3.pfg.pw/">"Open the hosted web app"</html::A>
                        "."
                    </html::P>
                </html::Body>
            </html::Html>
        }
    })
}

fn web_entry_point(build: &str) -> String {
    crate::web_page::page(
        crate::web_page::Page::Host,
        Some(format!("/data/{build}/web/")),
    )
}

fn upload_web(
    store: &Store<'_>,
    root: &Path,
    directory: &Path,
    prefix: &str,
) -> Result<(), String> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("cannot read {}: {error}", directory.display()))?;
    let mut paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("cannot list {}: {error}", directory.display()))?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            upload_web(store, root, &path, prefix)?;
        } else {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_str()
                .ok_or("a web filename is not UTF-8")?
                .replace('\\', "/");
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            store.put(
                &path.display().to_string(),
                &format!("{prefix}/{relative}"),
                &bytes,
                web_content_type(&path),
                true,
            )?;
        }
    }
    Ok(())
}

fn web_content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("webmanifest") => "application/manifest+json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn head_tree(repository: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(["rev-parse", "HEAD^{tree}"])
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git cannot name the tree of HEAD: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn read_build(path: &Path) -> Result<String, String> {
    let id = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let metadata = be_lib_build_id::Metadata::parse(&id)?;
    if metadata.program_id != "be-host" || metadata.default_server.is_none() {
        return Err(format!(
            "{} has no deployed program identity or default server; build through ./scripts/deploy",
            path.display()
        ));
    }
    Ok(metadata.id)
}

/// What runs on the server to swap in the files copied beside its own, and to switch the machine to
/// its configuration of the same commit, which is built while the last server still runs. A server
/// that refuses its data or fails to start answers nothing, though systemd started it, so the last
/// build and configuration are put back then, and the deployment fails before anything names the new
/// build.
fn swap(directory: &str, units: &str) -> String {
    let files = format!("be-server {}", be_lib_build_id::FILE);
    format!(
        "set -e
cd {directory}
rm -rf servers
mkdir servers
tar -xf servers.tar -C servers
last=$(readlink -f /run/current-system)
new=$(nix --extra-experimental-features 'nix-command flakes' build --no-link --print-out-paths \
  \"path:$PWD/servers?dir={CONFIGURATIONS}#nixosConfigurations.api.config.system.build.toplevel\")
rm -rf servers servers.tar
configure() {{
  if [ \"$last\" = \"$new\" ]; then return 0; fi
  nix-env --profile /nix/var/nix/profiles/system --set \"$1\" && \"$1/bin/switch-to-configuration\" switch
}}
chmod +x be-server.new
systemctl stop {units}
for file in {files}; do
  if [ -e $file ]; then mv $file $file.old; fi
  mv $file.new $file
done
if configure \"$new\"; then
  systemctl start {units} || true
  if curl -sS -m 20 --retry 30 --retry-delay 1 --retry-all-errors -o /dev/null {SERVER_ADDRESS}; then
    rm -f be-server.old {info}.old
    exit 0
  fi
fi
journalctl -u {units} -n 30 --no-pager
systemctl stop {units}
if [ -e be-server.old ]; then
  for file in {files}; do mv $file.old $file; done
fi
configure \"$last\" || true
systemctl start {units}
echo 'the new server or its configuration does not work, so the last ones were put back'
exit 1
",
        info = be_lib_build_id::FILE,
    )
}

/// What `live/be-release` becomes, or `None` when this deployment leaves it alone: it names the
/// build the server runs, so it moves only with a server swap, which always uploads `be` (`parse`
/// refuses `--skip-be` without `--skip-server`).
fn be_release(options: &Options, build: &str) -> Option<String> {
    (!options.skip_server && !options.skip_be).then(|| format!("{build}\n"))
}

/// The headers the pull zone must send with a file for the web build to work: the bundle's page
/// is cross-origin isolated, and its service worker, which the entry point at `/` registers from
/// the bundle, may answer for the whole origin (projects/be3/guides/hosting.md, The CDN).
fn required_headers(path: &str) -> &'static [(&'static str, &'static str)] {
    if !path.starts_with("data/") {
        &[]
    } else if path.ends_with("/web/index.html") {
        &[
            ("Cross-Origin-Opener-Policy", "same-origin"),
            ("Cross-Origin-Embedder-Policy", "require-corp"),
        ]
    } else if path.ends_with("/web/sw.js") {
        &[("Service-Worker-Allowed", "/")]
    } else {
        &[]
    }
}

fn download(client: &Storage, url: &str, required: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    let response = client
        .agent(url)
        .get(url)
        .call()
        .map_err(|error| format!("reading {url} back failed: {error}"))?;
    for (name, expected) in required {
        if response.header(name) != Some(*expected) {
            return Err(format!(
                "{url} needs {name}: {expected}; configure the Bunny pull-zone response headers before deployment"
            ));
        }
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|error| format!("reading {url} back failed: {error}"))?;
    Ok(bytes)
}

fn shell(options: &Options, program: &str, arguments: &[&str]) -> Result<(), String> {
    println!("{program} {}", arguments.join(" "));
    if options.dry_run {
        return Ok(());
    }
    let status = Command::new(program)
        .args(arguments)
        .status()
        .map_err(|error| format!("could not run {program}: {error}"))?;
    match status.success() {
        true => Ok(()),
        false => Err(format!(
            "{program} {} failed ({status})",
            arguments.join(" ")
        )),
    }
}

#[cfg(test)]
mod tests;
