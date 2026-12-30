use std::{
    collections::HashSet,
    fs,
    net::SocketAddr,
    path::PathBuf,
    sync::{Mutex, mpsc},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{mpsc::UnboundedReceiver, mpsc::UnboundedSender, oneshot},
};

use be_tool_build_helper_protocol::Manifest;

use super::*;
use crate::{
    host::{Host, Limits},
    queue::{Backend, Log, Refused},
};

mod a_command_that_takes_too_long_is_stopped_with_all_it_began;
mod a_failed_build_says_why_and_is_built_again_when_asked;
mod a_published_manifest_answers_succeeded_without_queueing;
mod asking_twice_queues_one_build;
mod builds_stop_on_a_full_disk;
mod commits_not_on_a_branch_are_refused;
mod commits_that_cannot_be_built_say_why;
mod the_log_waits_for_new_bytes_and_says_the_final_state;
mod the_position_counts_the_builds_ahead;
mod the_zone_keeps_the_builds_last_asked_for;
mod what_a_killed_git_left_is_put_right;
mod what_names_no_build_is_not_found;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "89abcdef0123456789abcdef0123456789abcdef";
const THIRD: &str = "fedcba9876543210fedcba9876543210fedcba98";

struct Fake {
    published: Mutex<HashSet<String>>,
    refused: HashSet<String>,
    unreached: Mutex<bool>,
    /// Whether another request's build is published while one is looked at.
    overtaken: Mutex<bool>,
    built: Mutex<Vec<String>>,
    started: UnboundedSender<String>,
    finish: Mutex<mpsc::Receiver<Result<(), String>>>,
}

impl Backend for Fake {
    fn published(&self, commit: &str) -> Option<Manifest> {
        let published = self.published.lock().unwrap().contains(commit);
        published.then(|| Manifest {
            sha256: commit.to_owned(),
            size: 3,
        })
    }

    fn allowed(&self, commit: &str) -> Result<(), Refused> {
        if *self.unreached.lock().unwrap() {
            return Err(Refused::Later("GitHub is away".to_owned()));
        }
        if *self.overtaken.lock().unwrap() {
            self.published.lock().unwrap().insert(commit.to_owned());
        }
        match self.refused.contains(commit) {
            true => Err(Refused::Never("it is on no branch".to_owned())),
            false => Ok(()),
        }
    }

    fn build(&self, commit: &str, log: &Log) -> Result<(), String> {
        self.built.lock().unwrap().push(commit.to_owned());
        log.line(&format!("building {commit}"));
        let _ = self.started.send(commit.to_owned());
        let result = (self.finish.lock().unwrap().recv()).unwrap_or_else(|_| Err("stopped".into()));
        log.line("done");
        if result.is_ok() {
            self.published.lock().unwrap().insert(commit.to_owned());
        }
        result
    }
}

struct Response {
    status: String,
    body: String,
}

impl Response {
    fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

struct Running {
    directory: PathBuf,
    address: SocketAddr,
    fake: Arc<Fake>,
    started: UnboundedReceiver<String>,
    finish: mpsc::Sender<Result<(), String>>,
    stop: oneshot::Sender<()>,
    server: tokio::task::JoinHandle<io::Result<()>>,
}

async fn start(name: &str) -> Running {
    start_with(name, &[]).await
}

async fn start_with(name: &str, refused: &[&str]) -> Running {
    let directory =
        std::env::temp_dir().join(format!("build-helper-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let (started_sender, started) = tokio::sync::mpsc::unbounded_channel();
    let (finish, finishing) = mpsc::channel();
    let fake = Arc::new(Fake {
        published: Mutex::default(),
        unreached: Mutex::default(),
        overtaken: Mutex::default(),
        refused: refused.iter().map(|commit| (*commit).to_owned()).collect(),
        built: Mutex::default(),
        started: started_sender,
        finish: Mutex::new(finishing),
    });
    let backend = Arc::clone(&fake) as Arc<dyn Backend>;
    let builds = queue::Builds::new(backend, &directory.join("state")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(serve(listener, builds, async {
        let _ = stopped.await;
    }));
    Running {
        directory,
        address,
        fake,
        started,
        finish,
        stop,
        server,
    }
}

impl Running {
    async fn request(&self, method: &str, path: &str) -> Response {
        let mut stream = TcpStream::connect(self.address).await.unwrap();
        stream
            .write_all(format!("{method} {path} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        Response {
            status: head.lines().next().unwrap().to_owned(),
            body: body.to_owned(),
        }
    }

    async fn ask(&self, commit: &str) -> serde_json::Value {
        let asked = self.request("POST", &format!("/builds/{commit}")).await;
        assert_eq!(asked.status, "HTTP/1.1 200 OK", "{}", asked.body);
        asked.json()
    }

    /// Waits for news past byte `from` of the log.
    async fn news(&self, commit: &str, from: u64) -> serde_json::Value {
        let path = format!("/builds/{commit}?from={from}");
        self.request("GET", &path).await.json()
    }

    async fn started(&mut self) -> String {
        self.started.recv().await.unwrap()
    }

    fn finish(&self, result: Result<(), String>) {
        self.finish.send(result).unwrap();
    }

    /// What is said of the build once it has ended.
    async fn ended(&self, commit: &str) -> serde_json::Value {
        let mut from = 0;
        loop {
            let news = self.news(commit, from).await;
            if news["state"] == "succeeded" || news["state"] == "failed" {
                return news;
            }
            from = news["length"].as_u64().unwrap();
        }
    }

    fn built(&self) -> Vec<String> {
        self.fake.built.lock().unwrap().clone()
    }

    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.server.await.unwrap().unwrap();
        fs::remove_dir_all(self.directory).unwrap();
    }
}

/// A host of its own directory, whose checkout is a clone of `origin` there.
fn host(name: &str) -> Host {
    let directory =
        std::env::temp_dir().join(format!("build-helper-host-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    Host {
        checkout: directory.join("checkout"),
        keystore: directory.join("keystore"),
        repository: format!("file://{}", directory.join("origin").display()),
        zone: "http://127.0.0.1:1".to_owned(),
        storage: be_tool_storage::Storage::new(Some("key".to_owned())),
        limits: Limits {
            free_to_begin: 0,
            free_to_go_on: 0,
            ..Limits::default()
        },
        git: Mutex::default(),
        state: directory.join("state"),
    }
}

fn directory(host: &Host) -> PathBuf {
    host.state.parent().unwrap().to_owned()
}

/// Runs git in `origin`.
fn git(host: &Host, arguments: &[&str]) -> String {
    let origin = directory(host).join("origin");
    fs::create_dir_all(&origin).unwrap();
    let ran = std::process::Command::new("git")
        .args(["-c", "user.name=test", "-c", "user.email=test@test"])
        .args(arguments)
        .current_dir(origin)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(ran.status.success(), "{arguments:?}: {said}");
    String::from_utf8(ran.stdout).unwrap().trim().to_owned()
}

/// Commits `path` to the branch that is checked out in `origin`, and returns the commit.
fn commit(host: &Host, path: &str, contents: &str) -> String {
    let file = directory(host).join("origin").join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
    git(host, &["add", "."]);
    git(host, &["commit", "-q", "-m", "test"]);
    git(host, &["rev-parse", "HEAD"])
}

fn log(host: &Host) -> Log {
    struct Nothing;
    impl Backend for Nothing {
        fn published(&self, _: &str) -> Option<Manifest> {
            None
        }
        fn allowed(&self, _: &str) -> Result<(), Refused> {
            Ok(())
        }
        fn build(&self, _: &str, _: &Log) -> Result<(), String> {
            Ok(())
        }
    }
    let builds = queue::Builds::new(Arc::new(Nothing), &host.state).unwrap();
    Log::open(builds, COMMIT.to_owned()).unwrap()
}
