use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

use be_lib_sha256::sha256_read;
use be_lib_window_system::app::Waker;

use crate::apps::{self, App};
use crate::device::Device;
use crate::github::{self, Entry, Filter, PullRequest};
use crate::net::Http;

const MAX_IMAGE_WIDTH: u32 = 1200;

pub(crate) struct Pixels {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

pub(crate) enum Event {
    PullRequests(Filter, Result<Vec<PullRequest>, String>),
    Timeline(u64, Result<Vec<Entry>, String>),
    Image(String, Result<Pixels, String>),
    Apps(apps::Event),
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
            // One that cannot be read counts as another build than any deployed.
            let read = File::open(&apk).and_then(sha256_read);
            let sha256 = read.map(|(sha256, _)| sha256).unwrap_or_default();
            hashed.insert(apk, sha256.clone());
            Some((app, sha256))
        });
        found.collect()
    }

    pub(crate) fn list(&self, filter: Filter) {
        self.background(move |tasks| {
            Event::PullRequests(filter, github::pull_requests(tasks.http(), filter))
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

    pub(crate) fn image(&self, url: String) {
        self.background(move |tasks| {
            let pixels = github::download(tasks.http(), &url).and_then(|bytes| decode(&bytes));
            Event::Image(url, pixels)
        });
    }
}

fn decode(bytes: &[u8]) -> Result<Pixels, String> {
    let decoded = image::load_from_memory(bytes).map_err(|error| error.to_string())?;
    let decoded = if decoded.width() > MAX_IMAGE_WIDTH {
        let height = (u64::from(decoded.height()) * u64::from(MAX_IMAGE_WIDTH)
            / u64::from(decoded.width()))
        .max(1) as u32;
        decoded.resize_exact(
            MAX_IMAGE_WIDTH,
            height,
            image::imageops::FilterType::Triangle,
        )
    } else {
        decoded
    };
    let rgba = decoded.to_rgba8();
    if rgba.width() == 0 || rgba.height() == 0 {
        return Err("the image is empty".to_owned());
    }
    Ok(Pixels {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}
