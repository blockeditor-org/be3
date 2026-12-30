use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

use be_lib_sha256::sha256_read;
use be_lib_window_system::app::Waker;

use crate::apps::{self, App};
use crate::builds;
use crate::device::Device;
use crate::github::{self, Commit, Entry, Filter, PullRequest};
use crate::net::Http;
use crate::pictures::{Pixels, Queue};

pub(crate) enum Event {
    PullRequests(Filter, Result<Vec<PullRequest>, String>),
    Timeline(u64, Result<Vec<Entry>, String>),
    Image(String, Result<Pixels, String>),
    Branches(Result<Vec<String>, String>),
    Commits(String, Result<Vec<Commit>, String>),
    Apps(apps::Event),
    Builds(builds::Event),
}

/// What the launcher does beside its frames: each task runs on a thread of its own and sends the
/// event it ends in, which wakes the window.
#[derive(Clone)]
pub(crate) struct Tasks {
    root: PathBuf,
    http: Arc<dyn Http>,
    device: Arc<dyn Device>,
    sender: Sender<Event>,
    waker: Arc<OnceLock<Waker>>,
    hashed: Arc<Mutex<HashMap<PathBuf, String>>>,
    pictures: Queue,
}

impl Tasks {
    pub(crate) fn new(
        root: PathBuf,
        http: Arc<dyn Http>,
        device: Arc<dyn Device>,
        sender: Sender<Event>,
    ) -> Self {
        Self {
            root,
            http,
            device,
            sender,
            waker: Arc::default(),
            hashed: Arc::default(),
            pictures: Queue::default(),
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn http(&self) -> &dyn Http {
        &*self.http
    }

    pub(crate) fn device(&self) -> &dyn Device {
        &*self.device
    }

    pub(crate) fn set_waker(&self, waker: Waker) {
        let _ = self.waker.set(waker);
    }

    pub(crate) fn send(&self, event: Event) {
        let _ = self.sender.send(event);
        if let Some(waker) = self.waker.get() {
            waker.wake();
        }
    }

    pub(crate) fn background(&self, work: impl FnOnce(&Tasks) -> Event + Send + 'static) {
        self.background_if(|tasks| Some(work(tasks)));
    }

    pub(crate) fn background_if(
        &self,
        work: impl FnOnce(&Tasks) -> Option<Event> + Send + 'static,
    ) {
        let tasks = self.clone();
        thread::spawn(move || {
            if let Some(event) = work(&tasks) {
                tasks.send(event);
            }
        });
    }

    /// The hash of the APK of each app that is installed. Android installs each APK at a path of its
    /// own, so one read before is not read again.
    pub(crate) fn installed(&self) -> HashMap<App, String> {
        let mut hashed = self.hashed.lock().unwrap_or_else(PoisonError::into_inner);
        let found = App::ALL.into_iter().filter_map(|app| {
            let apk = self.device.apk(app.package())?;
            if let Some(sha256) = hashed.get(&apk) {
                return Some((app, sha256.clone()));
            }
            match File::open(&apk).and_then(sha256_read) {
                Ok((sha256, _)) => {
                    hashed.insert(apk, sha256.clone());
                    Some((app, sha256))
                }
                // It counts as another build than any deployed until it can be read.
                Err(error) => {
                    eprintln!("{}: {error}", apk.display());
                    Some((app, String::new()))
                }
            }
        });
        found.collect()
    }

    /// Remembers that the APK `app` is installed from hashes to `sha256`.
    pub(crate) fn know(&self, app: App, sha256: String) {
        if let Some(apk) = self.device.apk(app.package()) {
            let mut hashed = self.hashed.lock().unwrap_or_else(PoisonError::into_inner);
            hashed.insert(apk, sha256);
        }
    }

    pub(crate) fn list(&self, filter: Filter) {
        self.background(move |tasks| {
            Event::PullRequests(filter, github::pull_requests(tasks.http(), filter))
        });
    }

    pub(crate) fn branches(&self) {
        self.background(|tasks| Event::Branches(github::branches(tasks.http())));
    }

    pub(crate) fn commits(&self, reference: String) {
        self.background(move |tasks| {
            let commits = github::commits(tasks.http(), &reference);
            Event::Commits(reference, commits)
        });
    }

    pub(crate) fn timeline(&self, pull_request: PullRequest) {
        self.background(move |tasks| {
            Event::Timeline(
                pull_request.number,
                github::timeline(tasks.http(), &pull_request),
            )
        });
    }

    pub(crate) fn forget_images(&self) {
        self.pictures.clear();
    }

    pub(crate) fn image(&self, url: String) {
        self.pictures.push(url, self);
    }
}
