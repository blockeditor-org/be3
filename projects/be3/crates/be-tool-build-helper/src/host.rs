use std::{
    fs, io,
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::{
        Mutex,
        mpsc::{self, RecvTimeoutError},
    },
    time::{Duration, Instant, SystemTime},
};

use be_lib_sha256::{sha256, sha256_read};
use be_tool_build_helper_protocol::{Manifest, file_url, manifest_url};
use be_tool_storage::{Body, Storage};
use rustix::process::{Pid, Signal, kill_process_group};
use serde::{Deserialize, Serialize};

use crate::queue::{Backend, Log, Refused};

/// The variable the storage zone's key is read from. Neither it nor CI's keystore is kept from what a
/// build runs: the commit's own `./scripts/buck` runs here as this service's user, so whoever can push
/// a branch has both, as through a workflow. They must open nothing that is deployed: the zone holds
/// builds to try and the bootstrap, which its pin checks, and the keystore signs `com.be3.host.ci` alone.
pub const STORAGE_KEY: &str = "BUNNY_STORAGE_KEY";

/// How many builds the zone keeps, about 200 MB each: those last asked for.
const KEPT_BUILDS: usize = 20;

/// What stays in the checkout between builds.
const OUTPUTS: [&str; 2] = ["buck-out", "target"];

const APK: &str = "//projects/be3/crates/be-host:android-dist";
const BUILD_INFO: &str = "//projects/be3/buck/program:build-info.json";
const TOOL: &str = "//projects/be3/crates/be-tool-local:release";

/// Where `BUILD_INFO` is, the youngest of the three targets.
const TARGETS: &str = "projects/be3/buck/program/BUCK";

const FETCH: Duration = Duration::from_secs(40);
/// How long git may look for something in what was fetched.
const LOOK: Duration = Duration::from_secs(5);
const CLONE: Duration = Duration::from_secs(900);
const STOP_BUCK: Duration = Duration::from_secs(60);

/// How long what is stopped has to end, which is when git removes its locks.
const GRACE: Duration = Duration::from_secs(10);

/// How often a command that says nothing is looked at.
const TICK: Duration = Duration::from_secs(1);

pub struct Limits {
    pub build: Duration,
    /// The bytes free on the disk that a build begins with, and that it is stopped below.
    pub free_to_begin: u64,
    pub free_to_go_on: u64,
    /// The bytes that `OUTPUTS` may hold between builds, and git's directory.
    pub outputs: u64,
    pub git: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            build: Duration::from_secs(3600),
            free_to_begin: 25 << 30,
            free_to_go_on: 12 << 30,
            outputs: 8 << 30,
            git: 3 << 30,
        }
    }
}

/// Builds be-host's APK at a commit in the helper's own checkout and uploads it to the be3-ci
/// zone: the APK as `files/SHA256`, then the manifest `builds/COMMIT.json`, so a manifest that
/// exists names a file that does. Only commits on a branch of `origin` are built, whose writers
/// are trusted with the build server already, so a fork's code never runs here.
pub struct Host {
    /// Its own clone of `repository`, which [`Self::prepare`] makes.
    pub checkout: PathBuf,
    /// Holds `builds/COMMIT.json`, a [`Kept`] for each build that the zone may hold something of, last
    /// touched when it was last asked for.
    pub state: PathBuf,
    pub keystore: PathBuf,
    pub repository: String,
    pub zone: String,
    pub storage: Storage,
    pub limits: Limits,
    /// Held while the branches are fetched or the checkout is replaced.
    pub git: Mutex<()>,
}

/// When a command is stopped: at a time, or with so few bytes free on the disk.
pub(crate) struct Stop {
    pub(crate) at: Instant,
    pub(crate) free: u64,
}

impl Stop {
    fn after(time: Duration) -> Self {
        Self {
            at: Instant::now() + time,
            free: 0,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    manifest: Manifest,
    /// Whether all of it was uploaded.
    published: bool,
}

impl Backend for Host {
    fn published(&self, commit: &str) -> Option<Manifest> {
        let kept = self.read(commit).filter(|kept| kept.published)?;
        let path = self.kept(commit);
        let touched = fs::File::options().append(true).open(&path);
        if let Err(error) = touched.and_then(|file| file.set_modified(SystemTime::now())) {
            tracing::warn!("{}: {error}", path.display());
        }
        Some(kept.manifest)
    }

    fn allowed(&self, commit: &str) -> Result<(), Refused> {
        let _git = self.git.lock().unwrap();
        let git = |time: Duration, arguments: &[&str]| {
            let mut said = Vec::new();
            let mut command = self.command("git");
            if arguments[0] != "fetch" {
                // Every branch's commits are here now. Asking the repository for this one could also fail
                // as if it were not there.
                command.env("GIT_NO_LAZY_FETCH", "1");
            }
            let ran = self.finish(command.args(arguments), &Stop::after(time), &mut |piece| {
                said.extend_from_slice(piece)
            });
            let said = String::from_utf8_lossy(&said);
            match ran {
                Ok((status, out)) if status.code() == Some(0) => Ok(Some(out)),
                // How `cat-file` says that something is not there.
                Ok((status, _)) if status.code() == Some(1) => Ok(None),
                Ok((status, _)) => Err(format!("{status}: {said}")),
                Err(error) => Err(error),
            }
            .map_err(|error| {
                tracing::warn!("git {arguments:?}: {error}");
                Refused::Later("The build service could not read the repository.".to_owned())
            })
        };
        let heads = "+refs/heads/*:refs/remotes/origin/*";
        git(FETCH, &["fetch", "--quiet", "--prune", "origin", heads])?;
        let branches = match git(LOOK, &["cat-file", "-e", commit])? {
            Some(_) => git(LOOK, &["branch", "-r", "--contains", commit])?,
            None => None,
        };
        if branches.is_none_or(|branches| branches.trim_ascii().is_empty()) {
            let why = "No branch of the repository has this commit: its branch is gone, or it is a fork's.";
            return Err(Refused::Never(why.to_owned()));
        }
        let targets = git(LOOK, &["ls-tree", commit, TARGETS])?.unwrap_or_default();
        if targets.is_empty() {
            let why = "This commit is from before 18 December 2026 and has no app that can be built here.";
            return Err(Refused::Never(why.to_owned()));
        }
        Ok(())
    }

    fn build(&self, commit: &str, log: &Log) -> Result<(), String> {
        let stop = Stop {
            free: self.limits.free_to_go_on,
            ..Stop::after(self.limits.build)
        };
        log.line(&format!("Building {commit}"));
        self.make_room(log)?;
        let built = (self.check_out(commit, &stop, log)).and_then(|()| self.apk(&stop, log));
        // buck2's daemon holds gigabytes of memory, outlives the command that began it, and nothing
        // else builds here.
        let mut kill = self.command("scripts/buck");
        if let Err(error) = self.logged(kill.arg("kill"), &Stop::after(STOP_BUCK), log) {
            log.line(&error);
        }
        let published = built.and_then(|apk| self.publish(commit, &apk, log));
        self.tidy(log);
        published
    }
}

impl Host {
    /// Makes the checkout, or puts right what a stop in the middle of something left of it.
    pub fn prepare(&self) -> Result<(), String> {
        fs::create_dir_all(&self.state)
            .map_err(|error| format!("{}: {error}", self.state.display()))?;
        let git = self.checkout.join(".git");
        if git.exists() {
            return remove_locks(&git).map_err(|error| format!("{}: {error}", git.display()));
        }
        tracing::info!("cloning {}", self.repository);
        self.clone_anew()
    }

    /// The history without the files' contents, which git fetches as it checks a commit out.
    fn clone_anew(&self) -> Result<(), String> {
        let [new, old] = ["new", "old"].map(|name| self.checkout.with_extension(name));
        let told = |error: io::Error| format!("{}: {error}", self.checkout.display());
        remove(&new).and_then(|()| remove(&old)).map_err(told)?;
        let mut clone = Command::new("git");
        clone
            .args(["clone", "--quiet", "--filter=blob:none", "--no-checkout"])
            .arg(&self.repository)
            .arg(&new);
        self.run(&mut clone, &Stop::after(CLONE), &mut |said| {
            tracing::warn!("{}", String::from_utf8_lossy(said).trim());
        })?;
        {
            let _git = self.git.lock().unwrap();
            if self.checkout.exists() {
                fs::rename(&self.checkout, &old).map_err(told)?;
            }
            fs::rename(&new, &self.checkout).map_err(told)?;
        }
        remove(&old).map_err(told)
    }

    fn check_out(&self, commit: &str, stop: &Stop, log: &Log) -> Result<(), String> {
        // A git that was killed in an earlier build left these, which nothing but a build takes. A fetch
        // may hold the others now.
        for lock in ["index.lock", "HEAD.lock"] {
            let path = self.checkout.join(".git").join(lock);
            match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(format!("{}: {error}", path.display()));
                }
                _ => {}
            }
        }
        let mut checkout = self.command("git");
        checkout.args(["checkout", "--quiet", "--detach", "--force", commit]);
        self.logged(&mut checkout, stop, log)?;
        let mut clean = self.command("git");
        clean.args(["clean", "--quiet", "-ffdx"]);
        for output in OUTPUTS {
            clean.args(["-e", &format!("/{output}")]);
        }
        self.logged(&mut clean, stop, log).map(drop)
    }

    fn free(&self) -> Result<u64, String> {
        let disk = rustix::fs::statvfs(&self.state)
            .map_err(|error| format!("{}: {error}", self.state.display()))?;
        Ok(disk.f_bavail * disk.f_frsize)
    }

    fn has_free(&self, needed: u64) -> Result<(), String> {
        let free = self.free()?;
        match free < needed {
            true => Err(format!(
                "The build server's disk is too full: {} GB free, {} GB needed",
                free >> 30,
                needed >> 30
            )),
            false => Ok(()),
        }
    }

    fn make_room(&self, log: &Log) -> Result<(), String> {
        if self.has_free(self.limits.free_to_begin).is_err() {
            self.empty(log);
        }
        self.has_free(self.limits.free_to_begin)
    }

    fn empty(&self, log: &Log) {
        for output in OUTPUTS {
            if let Err(error) = remove(&self.checkout.join(output)) {
                log.line(&format!("{output} was not deleted: {error}"));
            }
        }
    }

    fn tidy(&self, log: &Log) {
        let outputs = OUTPUTS.map(|output| size(&self.checkout.join(output)));
        let full = self.has_free(self.limits.free_to_begin).is_err();
        if full || outputs.iter().sum::<u64>() > self.limits.outputs {
            self.empty(log);
        }
        // Each commit checked out leaves its files in there, and git never drops what it can fetch again.
        if size(&self.checkout.join(".git")) > self.limits.git
            && let Err(error) = self.clone_anew()
        {
            log.line(&format!("The checkout was not made anew: {error}"));
        }
    }

    fn kept(&self, commit: &str) -> PathBuf {
        self.state.join("builds").join(format!("{commit}.json"))
    }

    fn read(&self, commit: &str) -> Option<Kept> {
        serde_json::from_slice(&fs::read(self.kept(commit)).ok()?).ok()
    }

    fn keep(&self, commit: &str, kept: &Kept) -> Result<(), String> {
        let (path, new) = (self.kept(commit), self.state.join("build.new"));
        let json = serde_json::to_vec(kept).map_err(|error| error.to_string())?;
        fs::create_dir_all(self.state.join("builds"))
            .and_then(|()| fs::write(&new, json))
            .and_then(|()| fs::rename(&new, &path))
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    /// `program`, or what is at that path of the checkout, run there.
    fn command(&self, program: &str) -> Command {
        let mut command = match program.contains('/') {
            true => Command::new(self.checkout.join(program)),
            false => Command::new(program),
        };
        command.current_dir(&self.checkout);
        command
    }

    /// The signed APK, whose key never becomes an action's input: be-tool-local signs it here.
    fn apk(&self, stop: &Stop, log: &Log) -> Result<PathBuf, String> {
        let mut buck = self.command("scripts/buck");
        buck.args(["build", "-m", "release", "--show-full-output"])
            .args([APK, BUILD_INFO, TOOL]);
        let shown = String::from_utf8_lossy(&self.logged(&mut buck, stop, log)?).into_owned();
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
        self.logged(&mut sign, stop, log)?;
        Ok(signed)
    }

    fn publish(&self, commit: &str, apk: &Path, log: &Log) -> Result<(), String> {
        let told = |error: io::Error| format!("{}: {error}", apk.display());
        let (hash, size) = fs::File::open(apk).and_then(sha256_read).map_err(told)?;
        // A build of it that was not wholly uploaded may have had another APK.
        if self.kept(commit).exists() {
            self.forget(commit)?;
        }
        let manifest = Manifest { sha256: hash, size };
        let mut kept = Kept {
            manifest: manifest.clone(),
            published: false,
        };
        // Before the first upload, so that whatever comes between, the zone holds nothing unknown here.
        self.keep(commit, &kept)?;
        log.line(&format!("Uploading the APK, {} MB", size / 1_000_000));
        let kind = "application/octet-stream";
        let file = file_url(&self.zone, &manifest.sha256);
        (self.storage).put_content_addressed(&file, Body::File(apk), &manifest.sha256, kind)?;
        let json = serde_json::to_vec(&manifest).map_err(|error| error.to_string())?;
        let (url, kind) = (manifest_url(&self.zone, commit), "application/json");
        self.storage
            .put(&url, Body::Bytes(&json), &sha256(&json), kind)?;
        kept.published = true;
        self.keep(commit, &kept)?;
        log.line("Published");
        for error in self.prune() {
            log.line(&format!("An old build was not deleted: {error}"));
        }
        Ok(())
    }

    /// The commits whose builds are in the state, those last asked for first.
    fn builds(&self) -> Vec<String> {
        let entries = fs::read_dir(self.state.join("builds"))
            .into_iter()
            .flatten();
        let mut builds: Vec<(SystemTime, String)> = entries
            .flatten()
            .filter_map(|entry| {
                let asked = entry.metadata().and_then(|file| file.modified()).ok()?;
                let name = entry.file_name();
                Some((asked, name.to_str()?.strip_suffix(".json")?.to_owned()))
            })
            .collect();
        builds.sort_by_key(|(asked, _)| std::cmp::Reverse(*asked));
        builds.into_iter().map(|(_, commit)| commit).collect()
    }

    /// Deletes all but the builds last asked for from the zone, and what was not wholly uploaded. What
    /// could not be deleted is tried again after the next build.
    pub(crate) fn prune(&self) -> Vec<String> {
        let (published, broken): (Vec<_>, Vec<_>) = (self.builds().into_iter())
            .partition(|commit| self.read(commit).is_some_and(|kept| kept.published));
        let old = published.iter().skip(KEPT_BUILDS).chain(&broken);
        old.filter_map(|commit| self.forget(commit).err()).collect()
    }

    /// Deletes a build from the zone, its manifest first, and then from the state.
    fn forget(&self, commit: &str) -> Result<(), String> {
        let url = manifest_url(&self.zone, commit);
        let manifest = match self.read(commit) {
            Some(kept) => Some(kept.manifest),
            None => match self.storage.get(&url)? {
                Some(published) => serde_json::from_reader(published).ok(),
                None => None,
            },
        };
        self.storage.delete(&url)?;
        if let Some(Manifest { sha256, .. }) = manifest {
            // Two commits of one tree publish one file.
            let shared = self.builds().iter().any(|other| {
                let named = |kept: Kept| kept.manifest.sha256 == sha256;
                other != commit && self.read(other).is_some_and(named)
            });
            if !shared {
                self.storage.delete(&file_url(&self.zone, &sha256))?;
            }
        }
        fs::remove_file(self.kept(commit)).map_err(|error| error.to_string())
    }

    /// Runs `command` with what it says in the log.
    fn logged(&self, command: &mut Command, stop: &Stop, log: &Log) -> Result<Vec<u8>, String> {
        self.run(command, stop, &mut |said| log.write(said))
    }

    /// Runs `command`, which has to succeed, and returns its standard output.
    pub(crate) fn run(
        &self,
        command: &mut Command,
        stop: &Stop,
        said: &mut dyn FnMut(&[u8]),
    ) -> Result<Vec<u8>, String> {
        let (status, out) = self.finish(command, stop, said)?;
        match status.success() {
            true => Ok(out),
            false => Err(format!(
                "{} failed ({status})",
                command.get_program().to_string_lossy()
            )),
        }
    }

    /// Runs `command` to its end, and returns that and its standard output. It is stopped, with all that
    /// it began in its process group, when `stop` says so. What it leaves running in another group, as
    /// buck2's daemon is, is not waited for.
    fn finish(
        &self,
        command: &mut Command,
        stop: &Stop,
        said: &mut dyn FnMut(&[u8]),
    ) -> Result<(ExitStatus, Vec<u8>), String> {
        let shown = command.get_program().to_string_lossy().into_owned();
        let told = |error: io::Error| format!("{shown}: {error}");
        let mut child = command
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(told)?;
        let group = Pid::from_child(&child);
        let (pieces, heard) = mpsc::channel();
        read(child.stdout.take().unwrap(), true, pieces.clone());
        read(child.stderr.take().unwrap(), false, pieces);
        let mut collected = Vec::new();
        let mut stopped: Option<(String, Instant)> = None;
        let status = loop {
            match heard.recv_timeout(TICK) {
                Ok((true, piece)) => collected.extend(piece),
                Ok((false, piece)) => said(&piece),
                Err(ended) => {
                    if let Some(status) = child.try_wait().map_err(told)? {
                        break status;
                    }
                    if ended == RecvTimeoutError::Disconnected {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
            match &stopped {
                None => {
                    let go_on = match Instant::now() < stop.at {
                        true => self.has_free(stop.free),
                        false => Err("It took too long".to_owned()),
                    };
                    if let Err(why) = go_on {
                        let _ = kill_process_group(group, Signal::TERM);
                        stopped = Some((why, Instant::now() + GRACE));
                    }
                }
                Some((_, killed)) if Instant::now() >= *killed => {
                    let _ = kill_process_group(group, Signal::KILL);
                }
                Some(_) => {}
            }
        };
        if let Some((why, _)) = stopped {
            let _ = kill_process_group(group, Signal::KILL);
            return Err(format!("{why}, so {shown} was stopped"));
        }
        // What it said last may not have been read yet. Something it left running can hold the pipes open
        // for ever, so there is an end to it.
        let ends = Instant::now() + TICK;
        while let Some(left) = ends.checked_duration_since(Instant::now()) {
            match heard.recv_timeout(left) {
                Ok((true, piece)) => collected.extend(piece),
                Ok((false, piece)) => said(&piece),
                Err(_) => break,
            }
        }
        Ok((status, collected))
    }
}

/// Sends what `pipe` gives until its last writer is gone.
fn read(
    mut pipe: impl io::Read + Send + 'static,
    out: bool,
    pieces: mpsc::Sender<(bool, Vec<u8>)>,
) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        while let Ok(read @ 1..) = pipe.read(&mut chunk) {
            if pieces.send((out, chunk[..read].to_vec())).is_err() {
                return;
            }
        }
    });
}

fn remove(directory: &Path) -> io::Result<()> {
    match fs::remove_dir_all(directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes the locks that a git which was killed left in its directory.
fn remove_locks(directory: &Path) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path.ends_with("objects") {
                remove_locks(&path)?;
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension == "lock")
        {
            fs::remove_file(path)?;
        }
    }
    Ok(())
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
