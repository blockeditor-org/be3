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
use crate::queue::{Backend, Log};

mod a_failed_build_says_why_and_is_built_again_when_asked;
mod a_published_manifest_answers_succeeded_without_queueing;
mod asking_twice_queues_one_build;
mod commits_not_on_a_branch_are_refused;
mod the_log_waits_for_new_bytes_and_says_the_final_state;
mod the_position_counts_the_builds_ahead;
mod the_zone_keeps_the_builds_last_asked_for;
mod what_names_no_build_is_not_found;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "89abcdef0123456789abcdef0123456789abcdef";
const THIRD: &str = "fedcba9876543210fedcba9876543210fedcba98";

struct Fake {
    published: Mutex<HashSet<String>>,
    refused: HashSet<String>,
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

    fn allowed(&self, commit: &str) -> Result<(), String> {
        match self.refused.contains(commit) {
            true => Err("it is on no branch".to_owned()),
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
