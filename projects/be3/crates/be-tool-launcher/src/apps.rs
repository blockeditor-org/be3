use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use be_lib_build_id::{
    APP_APK, Download, Downloads, LAUNCHER_APK, LIVE_DOWNLOADS, downloads_directory,
};
use be_lib_sha256::{Digest as _, Sha256, finish, sha256_read};
use beui::reactive::*;

use crate::model::Loaded;
use crate::net::{Http, get};
use crate::tasks::{self, Tasks};

/// Where `./scripts/deploy` puts what it deploys (projects/be3/guides/hosting.md).
pub(crate) const MIRROR: &str = "https://be3.pfg.pw";

/// The certificate that CI and the build helper sign be-host with.
const CI_CERTIFICATE: &str = "54aa3cec11232f393fe92e0b72a99f8d3eb2fee5ba85848f25126dc6ab55f847";

const PROGRESS_STEP: u64 = 1 << 20;

/// An app the launcher installs. Which build of it is installed is told by the hash of its APK,
/// which Android keeps as it was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum App {
    /// The deployed be-host.
    Host,
    /// be-host as the build service built it of some commit. It is an app of its own, so it can be
    /// installed beside the deployed one.
    Build,
    Launcher,
}

impl App {
    pub(crate) const ALL: [Self; 3] = [Self::Host, Self::Build, Self::Launcher];

    pub(crate) fn package(self) -> &'static str {
        match self {
            Self::Host => "com.be3.host",
            Self::Build => "com.be3.host.ci",
            Self::Launcher => "com.be3.launcher",
        }
    }

    /// The name it is deployed under.
    /// What the certificate that signs its APK has to hash to: empty is the launcher's own.
    fn certificate(self) -> &'static str {
        match self {
            Self::Host | Self::Launcher => "",
            Self::Build => CI_CERTIFICATE,
        }
    }

    fn file(self) -> Option<&'static str> {
        match self {
            Self::Host => Some(APP_APK),
            Self::Build => None,
            Self::Launcher => Some(LAUNCHER_APK),
        }
    }
}

/// How what is installed stands to what is deployed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    /// What is installed is not known yet.
    Looking,
    Absent,
    /// It is `behind` when another build is known to be deployed.
    Installed {
        behind: bool,
    },
}

/// What came of asking the device to install or to remove an app.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) enum Answer {
    Done,
    Declined,
    Failed(String),
}

pub(crate) enum Event {
    Deployed(Result<Downloads, String>),
    /// The hash of the APK of each app that is installed.
    Found(HashMap<App, String>),
    Downloading {
        done: u64,
        total: u64,
    },
    Downloaded(Result<PathBuf, String>),
    /// The device could not even ask.
    Refused(String),
    /// The device asks the person, and answers under this number.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Asked(i32),
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    /// The person was not asked this, since the launcher was not seen.
    Unasked(i32),
    Answered(i32, Answer),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stage {
    Downloading {
        done: u64,
        total: u64,
    },
    /// Downloaded while nobody saw the launcher, from where Android lets it ask nothing.
    Waiting(PathBuf),
    /// Another build is installed, whose data this one may not read, so it goes first.
    Removing(PathBuf),
    Installing(PathBuf),
}

impl Stage {
    /// Whether the device was asked. It may never answer, so it can be asked again.
    pub(crate) fn asked(&self) -> bool {
        matches!(self, Self::Removing(_) | Self::Installing(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Work {
    pub(crate) app: App,
    sha256: String,
    pub(crate) stage: Stage,
    /// The number that the device answers its question under, once it asks.
    asked: Option<i32>,
}

impl Work {
    pub(crate) fn downloading(app: App, download: &Download) -> Self {
        Self {
            app,
            sha256: download.sha256.clone(),
            stage: Stage::Downloading {
                done: 0,
                total: download.size,
            },
            asked: None,
        }
    }

    /// Whether the device asks the person, and can be had to ask again: it may never say that they
    /// turned away from its question.
    pub(crate) fn asks(&self) -> bool {
        self.asked.is_some()
    }
}

/// The apps as they are installed and deployed, and the one being installed.
#[derive(Clone, Copy)]
pub(crate) struct Apps {
    tasks: Stored<Tasks>,
    pub(crate) deployed: Signal<Loaded<Downloads>>,
    installed: Signal<Option<HashMap<App, String>>>,
    pub(crate) work: Signal<Option<Work>>,
    pub(crate) problem: Signal<Option<(App, String)>>,
    seen: Signal<bool>,
}

impl Apps {
    pub(crate) fn new(tasks: Tasks) -> Self {
        Self {
            tasks: store(tasks),
            deployed: create_signal(Loaded::Loading),
            installed: create_signal(None),
            work: create_signal(None),
            problem: create_signal(None),
            seen: create_signal(true),
        }
    }

    pub(crate) fn refresh(&self) {
        self.look();
        self.tasks
            .value()
            .background(|tasks| tasks::Event::Apps(Event::Deployed(deployed(tasks.http()))));
    }

    /// Looks at what is installed, which changes outside the launcher too.
    fn look(&self) {
        self.tasks
            .value()
            .background(|tasks| tasks::Event::Apps(Event::Found(tasks.installed())));
    }

    pub(crate) fn seen(&self, seen: bool) {
        self.seen.set(seen);
        if !seen {
            return;
        }
        self.look();
        if let Some(Work {
            stage: Stage::Waiting(apk),
            ..
        }) = self.work.get_untracked()
        {
            self.ask(apk);
        }
    }

    pub(crate) fn standing(&self, app: App) -> Standing {
        let Some(installed) = self.installed.get() else {
            return Standing::Looking;
        };
        let Some(installed) = installed.get(&app) else {
            return Standing::Absent;
        };
        let deployed = self.download(app);
        Standing::Installed {
            behind: deployed.is_some_and(|deployed| deployed.sha256 != *installed),
        }
    }

    pub(crate) fn download(&self, app: App) -> Option<Download> {
        self.deployed.with(|deployed| match deployed {
            Loaded::Ready(deployed) => find(deployed, app).cloned(),
            _ => None,
        })
    }

    /// The hash of the installed APK of `app`.
    pub(crate) fn installed(&self, app: App) -> Option<String> {
        self.installed
            .with(|installed| installed.as_ref()?.get(&app).cloned())
    }

    pub(crate) fn open(&self, app: App) {
        self.problem.set(None);
        if let Err(error) = self.tasks.value().device().open(app.package()) {
            self.problem.set(Some((app, error)));
        }
    }

    /// Installs the deployed `app`, or asks the device again while it has not answered.
    pub(crate) fn install(&self, app: App) {
        let Loaded::Ready(deployed) = self.deployed.get_untracked() else {
            return;
        };
        if let Some(download) = find(&deployed, app).cloned() {
            let directory = downloads_directory(&deployed.build);
            let url = format!("{MIRROR}/{directory}/{}", download.name);
            self.fetch(app, url, download);
        }
    }

    /// Downloads `download` from `url` and has the device install it as `app`, or asks the device
    /// again while it has not answered.
    pub(crate) fn fetch(&self, app: App, url: String, download: Download) {
        match self.work.get_untracked() {
            Some(Work {
                app: asked,
                stage: Stage::Installing(apk) | Stage::Removing(apk),
                asked: Some(_),
                ..
            }) if asked == app => return self.ask(apk),
            Some(_) => return,
            None => {}
        }
        self.problem.set(None);
        self.work.set(Some(Work::downloading(app, &download)));
        self.tasks.value().background(move |tasks| {
            let mut reported = 0;
            let mut progress = |done: u64| {
                if done >= reported + PROGRESS_STEP {
                    reported = done;
                    let total = download.size;
                    tasks.send(tasks::Event::Apps(Event::Downloading { done, total }));
                }
            };
            let into = directory(tasks);
            let fetched = fetch(tasks.http(), &url, &download.sha256, &into, &mut progress);
            tasks::Event::Apps(Event::Downloaded(fetched))
        });
    }

    fn stage(&self, stage: Stage) {
        self.work.update(|work| {
            if let Some(work) = work {
                work.stage = stage;
            }
        });
    }

    /// Android lets an app that nobody sees ask nothing.
    fn ask_once_seen(&self, apk: PathBuf) {
        match self.seen.get_untracked() {
            true => self.ask(apk),
            false => self.stage(Stage::Waiting(apk)),
        }
    }

    fn ask(&self, apk: PathBuf) {
        let Some(work) = self.work.get_untracked() else {
            return;
        };
        let held = untrack(|| self.installed(work.app));
        let removes = work.app == App::Build && held.is_some_and(|held| held != work.sha256);
        self.work.set(Some(Work {
            stage: match removes {
                true => Stage::Removing(apk.clone()),
                false => Stage::Installing(apk.clone()),
            },
            asked: None,
            ..work.clone()
        }));
        self.tasks.value().background_if(move |tasks| {
            let (device, package) = (tasks.device(), work.app.package());
            let asked = match removes {
                true => device.uninstall(package),
                false => device.install(&apk, package, work.app.certificate()),
            };
            (asked.err()).map(|error| tasks::Event::Apps(Event::Refused(error)))
        });
    }

    fn fail(&self, error: String) {
        if let Some(work) = self.work.get_untracked() {
            self.work.set(None);
            self.problem.set(Some((work.app, error)));
        }
    }

    pub(crate) fn receive(&self, event: Event) {
        match event {
            Event::Deployed(deployed) => {
                self.deployed.set(match deployed {
                    Ok(deployed) => Loaded::Ready(deployed),
                    Err(error) => Loaded::Failed(error),
                });
            }
            Event::Found(installed) => {
                self.installed.set(Some(installed.clone()));
                let done = self.work.with_untracked(|work| {
                    work.as_ref().is_some_and(|work| {
                        matches!(work.stage, Stage::Installing(_))
                            && installed.get(&work.app) == Some(&work.sha256)
                    })
                });
                if done {
                    self.work.set(None);
                }
                self.tidy();
            }
            Event::Downloading { done, total } => self.stage(Stage::Downloading { done, total }),
            Event::Downloaded(Ok(apk)) => self.ask_once_seen(apk),
            Event::Unasked(asked) => {
                if let Some(Work {
                    stage: Stage::Installing(apk) | Stage::Removing(apk),
                    asked: Some(last),
                    ..
                }) = self.work.get_untracked()
                    && last == asked
                {
                    self.ask_once_seen(apk);
                }
            }
            Event::Downloaded(Err(error)) | Event::Refused(error) => self.fail(error),
            Event::Asked(asked) => self.work.update(|work| {
                if let Some(work) = work {
                    work.asked = Some(asked);
                }
            }),
            Event::Answered(asked, answer) => self.answered(asked, answer),
        }
    }

    fn answered(&self, asked: i32, answer: Answer) {
        let work = self.work.get_untracked();
        let Some(work) = work.filter(|work| work.asked == Some(asked)) else {
            // About something that was asked for before.
            return self.look();
        };
        match answer {
            Answer::Done => {
                if let Stage::Removing(apk) = work.stage {
                    self.installed.update(|installed| {
                        if let Some(installed) = installed {
                            installed.remove(&work.app);
                        }
                    });
                    return self.ask(apk);
                }
                self.work.set(None);
                self.installed.update(|installed| {
                    let installed = installed.get_or_insert_default();
                    installed.insert(work.app, work.sha256.clone());
                });
                self.tasks.value().background(move |tasks| {
                    tasks.know(work.app, work.sha256);
                    tasks::Event::Apps(Event::Found(tasks.installed()))
                });
            }
            Answer::Declined => self.work.set(None),
            Answer::Failed(error) => self.fail(format!("Android refused: {error}")),
        }
    }

    /// Deletes what was downloaded once it is installed. Until then it stays, since the launcher may
    /// have been stopped meanwhile, as Android stops it when the person allows it to install apps.
    fn tidy(&self) {
        let root = directory(&self.tasks.value());
        self.installed.with_untracked(|installed| {
            for sha256 in installed.iter().flat_map(HashMap::values) {
                let _ = fs::remove_file(root.join(apk_name(sha256)));
            }
        });
    }
}

fn find(deployed: &Downloads, app: App) -> Option<&Download> {
    let name = app.file()?;
    deployed.files.iter().find(|file| file.name == name)
}

fn deployed(http: &dyn Http) -> Result<Downloads, String> {
    let url = format!("{MIRROR}/{LIVE_DOWNLOADS}");
    let (status, body) = get(http, &url, &[])?;
    if status != 200 {
        return Err(format!("{url} answered {status}."));
    }
    serde_json::from_slice(&body).map_err(|error| format!("{url} is unreadable: {error}."))
}

fn apk_name(sha256: &str) -> String {
    format!("{sha256}.apk")
}

fn directory(tasks: &Tasks) -> PathBuf {
    tasks.root().join("downloads")
}

/// Downloads `url` into the directory `into`, which then holds nothing else, unless what hashes to
/// `sha256` is there already.
pub(crate) fn fetch(
    http: &dyn Http,
    url: &str,
    sha256: &str,
    into: &Path,
    progress: &mut dyn FnMut(u64),
) -> Result<PathBuf, String> {
    let target = into.join(apk_name(sha256));
    let held = File::open(&target).and_then(sha256_read);
    if held.is_ok_and(|(held, _)| held == sha256) {
        return Ok(target);
    }
    let _ = fs::remove_dir_all(into);
    fs::create_dir_all(into).map_err(|error| error.to_string())?;
    let mut hashing = Hashing {
        file: File::create(&target).map_err(|error| error.to_string())?,
        hasher: Sha256::new(),
        written: 0,
        progress,
    };
    let status = http.send("GET", url, &[], &mut hashing)?;
    if status != 200 {
        return Err(format!("{url} answered {status}."));
    }
    let Hashing { file, hasher, .. } = hashing;
    let received = finish(hasher);
    if received != sha256 {
        return Err(format!("{url} held {received}, not {sha256}."));
    }
    file.sync_all().map_err(|error| error.to_string())?;
    Ok(target)
}

struct Hashing<'a> {
    file: File,
    hasher: Sha256,
    written: u64,
    progress: &'a mut dyn FnMut(u64),
}

impl Write for Hashing<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.file.write(bytes)?;
        self.hasher.update(&bytes[..written]);
        self.written += written as u64;
        (self.progress)(self.written);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}
