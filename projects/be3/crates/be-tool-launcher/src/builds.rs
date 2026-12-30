use std::path::{Path, PathBuf};

use be_lib_build_id::Download;
use be_tool_build_helper_protocol::{Manifest, PUBLIC, Refusal, State, Status, file_url};
use beui::reactive::*;
use serde::{Deserialize, Serialize};

use crate::apps::{App, Apps};
use crate::net::Http;
use crate::tasks::{self, Tasks};

/// The build service (projects/be3/guides/build_helper.md), behind the build server's Caddy.
pub(crate) const SERVICE: &str = "https://nl.be3.pfg.pw/builds";

/// How many bytes of a build's log are kept to be read.
const LOG: usize = 16 * 1024;

/// A build of a commit, and what it published once that is known.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Build {
    pub(crate) commit: String,
    pub(crate) title: String,
    pub(crate) manifest: Option<Manifest>,
}

/// The build last asked for and the one installed, which are kept on the device.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Known {
    asked: Option<Build>,
    installed: Option<Build>,
}

/// How far the build service is with the build asked for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Progress {
    Asking,
    /// Behind so many other builds.
    Queued(usize),
    Building,
    /// The service could not be asked. It goes on building.
    Lost(String),
    Failed(String),
}

#[derive(Debug)]
pub(crate) enum Trouble {
    /// The service does not take the key.
    Key,
    Other(String),
}

pub(crate) enum Event {
    /// What came of asking for the `asked`th time.
    Heard {
        asked: u64,
        heard: Result<Status, Trouble>,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct Builds {
    tasks: Stored<Tasks>,
    apps: Apps,
    known: Signal<Known>,
    pub(crate) progress: Signal<Option<Progress>>,
    pub(crate) log: Signal<String>,
    /// How much of the log was heard.
    pub(crate) length: Signal<u64>,
    /// How often the service was asked: only the last answer counts.
    pub(crate) times: Signal<u64>,
    /// Whether the launcher was away since the service was last asked, which breaks the connection.
    stale: Signal<bool>,
    /// Whether the key has to be given first.
    pub(crate) locked: Signal<bool>,
    /// Whether that is because the service refused the one it was asked with.
    pub(crate) refused: Signal<bool>,
}

impl Builds {
    pub(crate) fn new(tasks: Tasks, apps: Apps) -> Self {
        let known = std::fs::read(known_file(tasks.root())).ok();
        let known: Known = known
            .and_then(|known| serde_json::from_slice(&known).ok())
            .unwrap_or_default();
        let waits = (known.asked.as_ref()).is_some_and(|asked| asked.manifest.is_none());
        let builds = Self {
            tasks: store(tasks),
            apps,
            known: create_signal(known),
            progress: create_signal(waits.then_some(Progress::Asking)),
            log: create_signal(String::new()),
            length: create_signal(0),
            times: create_signal(0),
            stale: create_signal(false),
            locked: create_signal(false),
            refused: create_signal(false),
        };
        if waits {
            builds.ask(false);
        }
        builds
    }

    /// The build asked for, while it is not the one installed.
    pub(crate) fn asked(&self) -> Option<Build> {
        let asked = self.known.with(|known| known.asked.clone())?;
        let installed = self.apps.installed(App::Build);
        let held = asked.manifest.as_ref().map(|manifest| &manifest.sha256);
        (installed.is_none() || held != installed.as_ref()).then_some(asked)
    }

    /// The build that is installed, if it was installed from here.
    pub(crate) fn installed(&self) -> Option<Build> {
        let sha256 = self.apps.installed(App::Build)?;
        self.known.with(|known| {
            let builds = [&known.asked, &known.installed];
            let mut builds = builds.into_iter().flatten();
            let made = |build: &&Build| {
                let manifest = build.manifest.as_ref();
                manifest.is_some_and(|manifest| manifest.sha256 == sha256)
            };
            builds.find(made).cloned()
        })
    }

    /// Whether the build of `commit` cannot be asked for: it already is, or another app or build is on
    /// its way to the device.
    pub(crate) fn busy(&self, commit: &str) -> bool {
        let asked = (self.known).with(|known| {
            known
                .asked
                .as_ref()
                .is_some_and(|asked| asked.commit == commit)
        });
        let waits = matches!(
            self.progress.get(),
            Some(Progress::Asking | Progress::Queued(_) | Progress::Building)
        );
        self.apps.work.with(Option::is_some) || asked && waits
    }

    /// Asks for the build of `commit`, to install it once it is there.
    pub(crate) fn install(&self, commit: &str, title: &str) {
        if untrack(|| self.busy(commit)) {
            return;
        }
        let installed = untrack(|| self.installed());
        self.keep(Known {
            asked: Some(Build {
                commit: commit.to_owned(),
                title: title.to_owned(),
                manifest: None,
            }),
            installed,
        });
        self.apps.problem.set(None);
        self.ask(true);
    }

    /// Asks for the same build again: one that failed or that the service has let go of is built, and
    /// one that is there is installed.
    pub(crate) fn again(&self) {
        self.apps.problem.set(None);
        self.ask(true);
    }

    pub(crate) fn unlock(&self, key: &str) {
        if key.trim().is_empty() {
            return;
        }
        let file = key_file(self.tasks.value().root());
        if let Err(error) = be_lib_prompt::save_private(&file, key.trim()) {
            self.progress.set(Some(Progress::Lost(error.to_string())));
            return;
        }
        self.locked.set(false);
        self.refused.set(false);
        self.ask(true);
    }

    /// Hears that the person sees the launcher, which may have lost the service meanwhile.
    pub(crate) fn seen(&self) {
        match self.progress.get_untracked() {
            Some(Progress::Lost(_)) => self.ask(false),
            _ => self.stale.set(true),
        }
    }

    pub(crate) fn reconnected(&self) {
        if let Some(Progress::Lost(_)) = self.progress.get_untracked() {
            self.ask(false);
        }
    }

    /// Asks the service how far the build is, or for the build to begin with.
    fn ask(&self, first: bool) {
        let Some(commit) =
            (self.known).with_untracked(|known| Some(known.asked.as_ref()?.commit.clone()))
        else {
            return;
        };
        let tasks = self.tasks.value();
        let Some(key) = read_key(tasks.root()) else {
            self.progress.set(None);
            self.locked.set(true);
            return;
        };
        if first {
            self.progress.set(Some(Progress::Asking));
            self.log.set(String::new());
            self.length.set(0);
        }
        self.stale.set(false);
        self.times.update(|times| *times += 1);
        let asked = self.times.get_untracked();
        let from = self.length.get_untracked();
        tasks.background(move |tasks| {
            let heard = hear(tasks.http(), &key, &commit, (!first).then_some(from));
            tasks::Event::Builds(Event::Heard { asked, heard })
        });
    }

    fn keep(&self, known: Known) {
        self.save(&known);
        self.known.set(known);
    }

    fn save(&self, known: &Known) {
        let file = known_file(self.tasks.value().root());
        let saved = serde_json::to_vec(known).map_err(std::io::Error::from);
        if let Err(error) = saved.and_then(|saved| std::fs::write(&file, saved)) {
            eprintln!("{}: {error}", file.display());
        }
    }

    fn fetch(&self, manifest: Manifest) {
        let url = file_url(PUBLIC, &manifest.sha256);
        let download = Download {
            name: String::new(),
            size: manifest.size,
            sha256: manifest.sha256,
        };
        self.apps.fetch(App::Build, url, download);
    }

    pub(crate) fn receive(&self, event: Event) {
        let Event::Heard { asked, heard } = event;
        if asked != self.times.get_untracked() {
            return;
        }
        let mut known = self.known.get_untracked();
        let Some(asked) = known.asked.as_mut() else {
            return;
        };
        let status = match heard {
            Ok(status) => status,
            Err(Trouble::Key) => {
                let _ = std::fs::remove_file(key_file(self.tasks.value().root()));
                self.progress.set(None);
                self.refused.set(true);
                self.locked.set(true);
                return;
            }
            Err(Trouble::Other(_)) if self.stale.get_untracked() => return self.ask(false),
            Err(Trouble::Other(error)) => {
                self.progress.set(Some(Progress::Lost(error)));
                return;
            }
        };
        self.log.update(|log| {
            log.push_str(&status.log);
            let start = log.len().saturating_sub(LOG);
            if let Some(line) = log.as_bytes()[start..]
                .iter()
                .position(|byte| *byte == b'\n')
                && start > 0
            {
                log.drain(..start + line + 1);
            }
        });
        self.length.set(status.length);
        match (status.state, status.manifest) {
            (State::Queued, _) => {
                let ahead = status.position.unwrap_or(0);
                self.progress.set(Some(Progress::Queued(ahead)));
                self.ask(false);
            }
            (State::Running, _) => {
                self.progress.set(Some(Progress::Building));
                self.ask(false);
            }
            (State::Succeeded, Some(manifest)) => {
                self.progress.set(None);
                asked.manifest = Some(manifest.clone());
                self.keep(known);
                self.fetch(manifest);
            }
            (State::Failed | State::Succeeded, _) => {
                let error = status.error.unwrap_or_default();
                self.progress.set(Some(Progress::Failed(error)));
                // The next start of the launcher does not ask for it again.
                known.asked = None;
                self.save(&known);
            }
        }
    }
}

/// Asks for the build of `commit`, or waits for what comes after byte `from` of its log. A service
/// that was restarted knows no build that was not finished, so it is asked for that again.
fn hear(http: &dyn Http, key: &str, commit: &str, from: Option<u64>) -> Result<Status, Trouble> {
    let authorization = format!("Bearer {key}");
    let send = |method: &str, url: &str| {
        let mut body = Vec::new();
        let headers = [("Authorization", authorization.as_str())];
        let status = http.send(method, url, &headers, &mut body);
        status.map(|status| (status, body)).map_err(Trouble::Other)
    };
    let url = format!("{SERVICE}/{commit}");
    let (mut status, mut body) = match from {
        Some(from) => send("GET", &format!("{url}?from={from}"))?,
        None => send("POST", &url)?,
    };
    if status == 404 && from.is_some() {
        (status, body) = send("POST", &url)?;
    }
    let refusal = || -> Option<String> {
        let refusal: Refusal = serde_json::from_slice(&body).ok()?;
        refusal.error
    };
    let unread = |why: String| Trouble::Other(format!("The build service {why}."));
    match status {
        200 => serde_json::from_slice(&body)
            .map_err(|error| unread(format!("sent what is unreadable: {error}"))),
        401 => Err(Trouble::Key),
        422 => Ok(Status {
            state: State::Failed,
            position: None,
            manifest: None,
            error: refusal(),
            log: String::new(),
            length: 0,
        }),
        status => Err(match refusal() {
            Some(error) => Trouble::Other(error),
            None => unread(format!("answered {status}")),
        }),
    }
}

fn known_file(files: &Path) -> PathBuf {
    files.join("builds.json")
}

fn key_file(files: &Path) -> PathBuf {
    files.join("build-service-key")
}

fn read_key(files: &Path) -> Option<String> {
    let key = std::fs::read_to_string(key_file(files)).ok()?;
    let key = key.trim();
    (!key.is_empty()).then(|| key.to_owned())
}
