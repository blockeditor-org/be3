use std::{
    collections::{HashMap, VecDeque},
    fs,
    io::{self, Read as _, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::sync::Notify;

use be_tool_build_helper_protocol::{Manifest, State, Status};

pub trait Backend: Send + Sync + 'static {
    /// What the build of `commit` published, if it still is.
    fn published(&self, commit: &str) -> Option<Manifest>;

    fn allowed(&self, commit: &str) -> Result<(), Refused>;

    /// Builds and publishes `commit`.
    fn build(&self, commit: &str, log: &Log) -> Result<(), String>;
}

/// Why a commit is not built.
pub enum Refused {
    /// It cannot be.
    Never(String),
    /// Whether it can be is not known now.
    Later(String),
}

/// A build that is not published: one waiting, running or failed.
struct Entry {
    state: State,
    error: Option<String>,
    length: u64,
}

#[derive(Default)]
struct Inner {
    builds: HashMap<String, Entry>,
    queue: VecDeque<String>,
    running: bool,
}

/// One build at a time, in the order asked. Asking again for a queued or running build returns
/// it, a published one answers `succeeded` without building, and asking again for a failed one
/// builds it again.
pub struct Builds {
    backend: Arc<dyn Backend>,
    logs: PathBuf,
    inner: Mutex<Inner>,
    changed: Notify,
    queued: Notify,
}

pub enum Asked {
    Status(Status),
    Refused(Refused),
}

/// How long a read of a build with nothing new waits while it is queued or running.
const LONG_POLL: Duration = Duration::from_secs(25);

impl Builds {
    pub fn new(backend: Arc<dyn Backend>, state: &Path) -> io::Result<Arc<Self>> {
        let logs = state.join("logs");
        // What it was building when it stopped is forgotten, and so are the logs.
        let _ = fs::remove_dir_all(&logs);
        fs::create_dir_all(&logs)?;
        Ok(Arc::new(Self {
            backend,
            logs,
            inner: Mutex::new(Inner::default()),
            changed: Notify::new(),
            queued: Notify::new(),
        }))
    }

    fn log_path(&self, commit: &str) -> PathBuf {
        self.logs.join(format!("{commit}.log"))
    }

    /// What is known of the build of `commit`, with its log from byte `from`.
    fn known(&self, commit: &str, from: u64) -> Option<Status> {
        let waiting = {
            let inner = self.inner.lock().unwrap();
            inner.builds.get(commit).map(|entry| {
                let position = (entry.state == State::Queued).then(|| {
                    let ahead = inner.queue.iter().take_while(|queued| *queued != commit);
                    ahead.count() + usize::from(inner.running)
                });
                Status {
                    state: entry.state,
                    position,
                    manifest: None,
                    error: entry.error.clone(),
                    log: String::new(),
                    length: entry.length,
                }
            })
        };
        let mut status = match waiting {
            Some(status) => status,
            None => Status {
                state: State::Succeeded,
                position: None,
                manifest: Some(self.backend.published(commit)?),
                error: None,
                log: String::new(),
                length: 0,
            },
        };
        // Only a build that is not published has a log.
        let mut log = match status.length > from {
            true => read_range(&self.log_path(commit), from, status.length).unwrap_or_default(),
            false => Vec::new(),
        };
        if status.state == State::Running {
            let lines = log.iter().rposition(|byte| *byte == b'\n');
            log.truncate(lines.map_or(0, |end| end + 1));
        }
        status.length = from + log.len() as u64;
        status.log = String::from_utf8_lossy(&log).into_owned();
        Some(status)
    }

    pub fn ask(&self, commit: &str) -> Asked {
        if let Some(status) = self.known(commit, 0)
            && status.state != State::Failed
        {
            return Asked::Status(status);
        }
        if let Err(error) = self.backend.allowed(commit) {
            return Asked::Refused(error);
        }
        {
            let mut inner = self.inner.lock().unwrap();
            let entry = inner.builds.get(commit);
            // A build that another request began may have been published since this one came.
            if entry.is_none_or(|entry| entry.state == State::Failed)
                && self.backend.published(commit).is_none()
            {
                let _ = fs::remove_file(self.log_path(commit));
                let queued = Entry {
                    state: State::Queued,
                    error: None,
                    length: 0,
                };
                inner.builds.insert(commit.to_owned(), queued);
                inner.queue.push_back(commit.to_owned());
                tracing::info!(commit, "queued");
                self.queued.notify_one();
            }
        }
        match self.known(commit, 0) {
            Some(status) => Asked::Status(status),
            None => Asked::Refused(Refused::Later("The build could not be queued.".to_owned())),
        }
    }

    /// Waits for news of the build of `commit` past byte `from` of its log.
    pub async fn wait(&self, commit: &str, from: u64) -> Option<Status> {
        let deadline = tokio::time::Instant::now() + LONG_POLL;
        loop {
            let notified = self.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let status = self.known(commit, from)?;
            let ended = matches!(status.state, State::Succeeded | State::Failed);
            if ended || !status.log.is_empty() || tokio::time::Instant::now() >= deadline {
                return Some(status);
            }
            let _ = tokio::time::timeout_at(deadline, notified).await;
        }
    }

    pub async fn run(self: Arc<Self>) {
        loop {
            let next = {
                let mut inner = self.inner.lock().unwrap();
                let next = inner.queue.pop_front();
                if let Some(commit) = &next {
                    inner.running = true;
                    inner.builds.get_mut(commit).unwrap().state = State::Running;
                }
                next
            };
            let Some(commit) = next else {
                self.queued.notified().await;
                continue;
            };
            tracing::info!(commit, "building");
            let builds = Arc::clone(&self);
            let building = commit.clone();
            let result = tokio::task::spawn_blocking(move || {
                let log = Log::open(builds, building.clone())
                    .map_err(|error| format!("could not open the build's log: {error}"))?;
                log.builds.backend.build(&building, &log)
            })
            .await
            .unwrap_or_else(|error| Err(format!("the build panicked: {error}")));
            tracing::info!(commit, ?result, "finished");
            {
                let mut inner = self.inner.lock().unwrap();
                inner.running = false;
                match result {
                    Ok(()) => {
                        inner.builds.remove(&commit);
                        let _ = fs::remove_file(self.log_path(&commit));
                    }
                    Err(error) => {
                        let entry = inner.builds.get_mut(&commit).unwrap();
                        entry.state = State::Failed;
                        entry.error = Some(error);
                    }
                }
            }
            self.changed.notify_waiters();
        }
    }
}

fn read_range(path: &Path, from: u64, to: u64) -> io::Result<Vec<u8>> {
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.take(to - from).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub struct Log {
    builds: Arc<Builds>,
    commit: String,
    file: Mutex<fs::File>,
}

impl Log {
    pub(crate) fn open(builds: Arc<Builds>, commit: String) -> io::Result<Self> {
        let file = fs::File::create(builds.log_path(&commit))?;
        Ok(Self {
            builds,
            commit,
            file: Mutex::new(file),
        })
    }

    pub fn write(&self, bytes: &[u8]) {
        {
            let mut file = self.file.lock().unwrap();
            if let Err(error) = file.write_all(bytes) {
                tracing::error!("could not write a build's log: {error}");
                return;
            }
            let mut inner = self.builds.inner.lock().unwrap();
            if let Some(entry) = inner.builds.get_mut(&self.commit) {
                entry.length += bytes.len() as u64;
            }
        }
        self.builds.changed.notify_waiters();
    }

    pub fn line(&self, text: &str) {
        self.write(format!("{text}\n").as_bytes());
    }
}
