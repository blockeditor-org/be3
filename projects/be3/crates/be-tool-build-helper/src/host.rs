use std::{
    collections::HashSet,
    fs,
    io::{self, Read as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::SystemTime,
};

use be_lib_sha256::{sha256, sha256_read};
use be_tool_build_helper_protocol::{Manifest, file_url, manifest_url};
use be_tool_storage::{Body, Storage};

use crate::queue::{Backend, Log};

pub const ZONE: &str = "https://storage.bunnycdn.com/be3-ci";

/// The variable the storage zone's key is read from, which nothing this runs is given.
pub const STORAGE_KEY: &str = "BUNNY_STORAGE_KEY";

/// How many builds the zone keeps, about 200 MB each: those last asked for.
const KEPT_BUILDS: usize = 20;

/// What `git clean -ffdx` keeps at the checkout's root between builds.
const KEPT: [&str; 2] = ["buck-out", "target"];

const APK: &str = "//projects/be3/crates/be-host:android-dist";
const BUILD_INFO: &str = "//projects/be3/buck/program:build-info.json";
const TOOL: &str = "//projects/be3/crates/be-tool-local:release";

/// Builds be-host's APK at a commit in the helper's own checkout and uploads it to the be3-ci
/// zone: the APK as `files/SHA256`, then the manifest `builds/COMMIT.json`, so a manifest that
/// exists names a file that does. Only commits on a branch of `origin` are built, whose writers
/// are trusted with the build server already, so a fork's code never runs here.
pub struct Host {
    pub checkout: PathBuf,
    /// Holds `builds/COMMIT.json`, the manifest of each build the zone keeps, last touched when it
    /// was last asked for.
    pub state: PathBuf,
    pub keystore: PathBuf,
    pub zone: String,
    pub storage: Storage,
    pub max_buck_out: u64,
    pub git: Mutex<()>,
}

impl Backend for Host {
    fn published(&self, commit: &str) -> Option<Manifest> {
        let path = self.kept(commit);
        let manifest = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
        let touched = fs::File::options().append(true).open(&path);
        if let Err(error) = touched.and_then(|file| file.set_modified(SystemTime::now())) {
            tracing::warn!("{}: {error}", path.display());
        }
        Some(manifest)
    }

    fn allowed(&self, commit: &str) -> Result<(), String> {
        let _git = self.git.lock().unwrap();
        let git = |arguments: &[&str]| {
            self.command("git")
                .args(arguments)
                .output()
                .map_err(|error| format!("could not run git: {error}"))
        };
        let heads = "+refs/heads/*:refs/remotes/origin/*";
        let fetch = git(&["fetch", "--quiet", "--prune", "origin", heads])?;
        if !fetch.status.success() {
            tracing::warn!(
                "git fetch failed: {}",
                String::from_utf8_lossy(&fetch.stderr).trim()
            );
        }
        let contains = git(&["branch", "-r", "--contains", commit])?;
        match contains.status.success() && !contains.stdout.trim_ascii().is_empty() {
            true => Ok(()),
            false => Err("only commits on a branch of the repository are built".to_owned()),
        }
    }

    fn build(&self, commit: &str, log: &Log) -> Result<(), String> {
        log.line(&format!("Building {commit}"));
        {
            let _git = self.git.lock().unwrap();
            let mut checkout = self.command("git");
            run(
                log,
                checkout.args(["checkout", "--detach", "--force", commit]),
            )?;
            let mut clean = self.command("git");
            clean.args(["clean", "-ffdx"]);
            for kept in KEPT {
                clean.args(["-e", &format!("/{kept}")]);
            }
            run(log, &mut clean)?;
        }
        let built = self.apk(log);
        // buck2's daemon holds gigabytes of memory, and nothing else builds here.
        let _ = run(log, self.command("scripts/buck").arg("kill"));
        let published = built.and_then(|apk| self.publish(commit, &apk, log));
        self.clean_if_large(log);
        published
    }
}

impl Host {
    fn kept(&self, commit: &str) -> PathBuf {
        self.state.join("builds").join(format!("{commit}.json"))
    }

    /// `program`, or what is at that path of the checkout, run there.
    fn command(&self, program: &str) -> Command {
        let mut command = match program.contains('/') {
            true => Command::new(self.checkout.join(program)),
            false => Command::new(program),
        };
        command.current_dir(&self.checkout).env_remove(STORAGE_KEY);
        command
    }

    /// The signed APK, whose key never becomes an action's input: be-tool-local signs it here.
    fn apk(&self, log: &Log) -> Result<PathBuf, String> {
        let mut buck = self.command("scripts/buck");
        buck.args(["build", "-m", "release", "--show-full-output"])
            .args([APK, BUILD_INFO, TOOL]);
        let shown = String::from_utf8_lossy(&run(log, &mut buck)?).into_owned();
        let output = |target: &str| {
            let built = shown.lines().filter_map(|line| line.split_once(' '));
            let mut built = built.filter(|(built, _)| built.strip_prefix("root") == Some(target));
            built
                .next()
                .map(|(_, path)| path.trim().to_owned())
                .ok_or_else(|| format!("buck2 printed no output of {target}"))
        };
        let signed = self.state.join("be-host.apk");
        let mut sign = self.command(&output(TOOL)?);
        sign.arg("apk-sign")
            .args(["--in", &output(APK)?, "--build-info", &output(BUILD_INFO)?])
            .arg("--out")
            .arg(&signed)
            .arg("--keystore")
            .arg(&self.keystore);
        run(log, &mut sign)?;
        Ok(signed)
    }

    fn publish(&self, commit: &str, apk: &Path, log: &Log) -> Result<(), String> {
        let told = |error: io::Error| format!("{}: {error}", apk.display());
        let (sha256, size) = fs::File::open(apk).and_then(sha256_read).map_err(told)?;
        log.line(&format!("Uploading the APK, {} MB", size / 1_000_000));
        let kind = "application/octet-stream";
        let file = file_url(&self.zone, &sha256);
        (self.storage).put_content_addressed(&file, Body::File(apk), &sha256, kind)?;
        self.put_manifest(commit, &Manifest { sha256, size })?;
        log.line("Published");
        for error in self.prune() {
            log.line(&format!("An old build was not deleted: {error}"));
        }
        Ok(())
    }

    fn put_manifest(&self, commit: &str, manifest: &Manifest) -> Result<(), String> {
        let json = serde_json::to_vec(manifest).map_err(|error| error.to_string())?;
        let (url, kind) = (manifest_url(&self.zone, commit), "application/json");
        self.storage
            .put(&url, Body::Bytes(&json), &sha256(&json), kind)?;
        let kept = self.kept(commit);
        fs::create_dir_all(self.state.join("builds"))
            .and_then(|()| fs::write(&kept, &json))
            .map_err(|error| format!("{}: {error}", kept.display()))
    }

    /// Deletes all but the builds last asked for from the zone, each one's manifest first. What
    /// could not be deleted is tried again after the next build.
    pub(crate) fn prune(&self) -> Vec<String> {
        let entries = fs::read_dir(self.state.join("builds"))
            .into_iter()
            .flatten();
        let mut builds: Vec<(SystemTime, String, Manifest)> = entries
            .flatten()
            .filter_map(|entry| {
                let asked = entry.metadata().and_then(|file| file.modified()).ok()?;
                let commit = entry
                    .file_name()
                    .to_str()?
                    .strip_suffix(".json")?
                    .to_owned();
                let manifest = serde_json::from_slice(&fs::read(entry.path()).ok()?).ok()?;
                Some((asked, commit, manifest))
            })
            .collect();
        builds.sort_by_key(|(asked, ..)| std::cmp::Reverse(*asked));
        let old = builds.split_off(builds.len().min(KEPT_BUILDS));
        // Two commits of one tree publish one file.
        let named: HashSet<&str> = (builds.iter())
            .map(|(.., manifest)| manifest.sha256.as_str())
            .collect();
        let deleted = old.iter().map(|(_, commit, manifest)| {
            self.storage.delete(&manifest_url(&self.zone, commit))?;
            if !named.contains(manifest.sha256.as_str()) {
                self.storage
                    .delete(&file_url(&self.zone, &manifest.sha256))?;
            }
            fs::remove_file(self.kept(commit)).map_err(|error| error.to_string())
        });
        deleted.filter_map(Result::err).collect()
    }

    fn clean_if_large(&self, log: &Log) {
        let size = size(&self.checkout.join("buck-out"));
        if size > self.max_buck_out {
            log.line(&format!("buck-out holds {} GB; cleaning it", size >> 30));
            let _ = run(log, self.command("scripts/buck").arg("clean"));
        }
    }
}

/// Runs `command` with what it says in the log, and returns its standard output.
fn run(log: &Log, command: &mut Command) -> Result<Vec<u8>, String> {
    let shown = command.get_program().to_string_lossy().into_owned();
    let (mut reader, writer) = io::pipe().map_err(|error| error.to_string())?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(writer)
        .spawn()
        .map_err(|error| format!("could not run {shown}: {error}"))?;
    // The command holds the pipe's writing end, which would keep the reader waiting.
    command.stderr(Stdio::null());
    let mut stdout = child.stdout.take().unwrap();
    let mut collected = Vec::new();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut chunk = [0u8; 8192];
            while let Ok(read @ 1..) = reader.read(&mut chunk) {
                log.write(&chunk[..read]);
            }
        });
        let _ = stdout.read_to_end(&mut collected);
    });
    let status = child.wait().map_err(|error| format!("{shown}: {error}"))?;
    match status.success() {
        true => Ok(collected),
        false => Err(format!("{shown} failed ({status})")),
    }
}

fn size(directory: &Path) -> u64 {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    entries
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => size(&entry.path()),
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}
