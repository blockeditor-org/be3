use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use be_lib_build_id::{APP_APK, Download, Downloads, LAUNCHER_APK};
use be_lib_sha256::sha256;
use be_sdk_test::DocumentTest;
use be_sdk_test::prelude::*;
use beui::Vec2;
use beui::reactive::{Get as _, Set as _, untrack};
use serde_json::{Value, json};

use be_tool_build_helper_protocol::{Manifest, PUBLIC, State as BuildState, Status, file_url};

use crate::LauncherProgram;
use crate::apps::{self, Answer, App, MIRROR, Stage, Work};
use crate::builds::{self, Progress, SERVICE};
use crate::device::Device;
use crate::github::{
    Entry, InlineComment, Person, PullRequest, State, Tone, hex_color, parse_pull_requests,
    parse_timeline, timeline_images,
};
use crate::markdown::{Block, blocks};
use crate::model::{Loaded, Model, Opened};
use crate::net::Http;
use crate::pictures::{decode, githubs};
use crate::tasks::{Event, Tasks};
use crate::time::{now, parse_timestamp, relative};

mod a_build_is_waited_for_and_replaces_the_one_installed;
mod a_build_that_failed_says_why_and_is_asked_for_again;
mod a_conversation_too_long_to_read_here_goes_on_on_github;
mod a_download_that_is_not_what_was_deployed_is_not_installed;
mod a_finger_has_48_points_for_everything_it_presses;
mod a_pull_request_opens_over_the_list_and_back_returns_to_it;
mod a_timeline_lists_the_description_reviews_commits_and_events;
mod a_version_without_an_android_app_says_so;
mod an_answer_about_an_earlier_question_changes_nothing;
mod an_apk_stays_until_it_is_installed;
mod android_is_asked_only_while_the_launcher_is_seen;
mod branches_and_commits_are_found_and_open_to_their_commits;
mod github_is_asked_for_the_list_once_until_it_is_old;
mod images_and_links_of_strangers_are_held_to_github_and_to_limits;
mod images_in_comments_and_tables_are_gathered_in_order;
mod markdown_becomes_paragraphs_lists_code_images_and_tables;
mod pull_requests_are_read_from_the_github_api;
mod the_app_counts_as_installed_when_android_says_so;
mod the_build_service_is_asked_with_its_key_which_is_asked_for_once;
mod the_deployed_app_is_downloaded_installed_and_opened;
mod the_image_viewer_keeps_its_close_button_on_a_narrow_screen;
mod the_launcher_says_when_a_newer_one_is_deployed;
mod timestamps_read_as_relative_times;
mod what_failed_without_a_network_is_asked_for_when_it_is_back;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const API: &str = "https://api.github.com/repos/blockeditor-org/be3";
const DAY: i64 = 24 * 60 * 60;
const LIVE: &str = "https://be3.pfg.pw/live/downloads.json";
const OPEN: &str = "https://api.github.com/repos/blockeditor-org/be3/pulls?state=open&sort=updated&direction=desc&per_page=100";

/// What the network answers, by URL, and what was asked of it.
#[derive(Default)]
struct Network {
    answers: Mutex<HashMap<String, (u16, Vec<u8>)>>,
    asked: Mutex<Vec<String>>,
}

impl Network {
    fn answer(&self, url: &str, status: u16, body: impl Into<Vec<u8>>) {
        let mut answers = self.answers.lock().unwrap();
        answers.insert(url.to_owned(), (status, body.into()));
    }

    /// Answers whoever asks for the build of `commit`, or for its log from byte `from`, `status`.
    fn build(&self, commit: &str, from: u64, status: &Status) {
        let body = serde_json::to_vec(status).unwrap();
        self.answer(&format!("{SERVICE}/{commit}"), 200, body.clone());
        self.answer(&format!("{SERVICE}/{commit}?from={from}"), 200, body);
    }

    fn asked(&self, url: &str) -> usize {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|asked| *asked == url).count()
    }

    /// Deploys `apks`, each the bytes of the file of its name, though said to be as large as the
    /// real ones.
    fn deploy(&self, build: &str, apks: &[(&str, &[u8])]) {
        let files = apks.iter().map(|(name, bytes)| {
            self.answer(&format!("{MIRROR}/data/{build}/app/{name}"), 200, *bytes);
            Download {
                name: (*name).to_owned(),
                size: large(name).size,
                sha256: sha256(bytes),
            }
        });
        let downloads = Downloads {
            build: build.to_owned(),
            files: files.collect(),
        };
        self.answer(LIVE, 200, serde_json::to_vec(&downloads).unwrap());
    }
}

impl Http for Network {
    fn send(
        &self,
        _method: &str,
        url: &str,
        headers: &[(&str, &str)],
        into: &mut dyn Write,
    ) -> Result<u16, String> {
        self.asked.lock().unwrap().push(url.to_owned());
        let key = ("Authorization", "Bearer the key");
        if url.starts_with(SERVICE) && !headers.contains(&key) {
            return Ok(401);
        }
        let answers = self.answers.lock().unwrap();
        let (status, body) = answers.get(url).cloned().unwrap_or((404, Vec::new()));
        into.write_all(&body).map_err(|error| error.to_string())?;
        Ok(status)
    }
}

/// A phone, whose packages are the files its APKs were copied to.
struct Android {
    root: PathBuf,
    packages: Mutex<HashMap<String, PathBuf>>,
    asked: Mutex<Sender<Vec<u8>>>,
    removed: Mutex<Sender<String>>,
    opened: Mutex<Vec<String>>,
}

impl Android {
    fn hold(&self, package: &str, apk: &[u8]) {
        let path = self.root.join(format!("{package}-{}.apk", sha256(apk)));
        std::fs::write(&path, apk).unwrap();
        let mut packages = self.packages.lock().unwrap();
        packages.insert(package.to_owned(), path);
    }
}

impl Device for Android {
    fn apk(&self, package: &str) -> Option<PathBuf> {
        self.packages.lock().unwrap().get(package).cloned()
    }

    fn install(&self, apk: &Path, _package: &str, _certificate: &str) -> Result<(), String> {
        let apk = std::fs::read(apk).map_err(|error| error.to_string())?;
        self.asked
            .lock()
            .unwrap()
            .send(apk)
            .map_err(|error| error.to_string())
    }

    fn uninstall(&self, package: &str) -> Result<(), String> {
        let removed = self.removed.lock().unwrap();
        removed
            .send(package.to_owned())
            .map_err(|error| error.to_string())
    }

    fn open(&self, package: &str) -> Result<(), String> {
        self.opened.lock().unwrap().push(package.to_owned());
        Ok(())
    }

    fn open_url(&self, url: &str) {
        self.opened.lock().unwrap().push(url.to_owned());
    }
}

/// The launcher on a phone.
struct Phone {
    test: DocumentTest,
    model: Model,
    events: Receiver<Event>,
    network: Arc<Network>,
    android: Arc<Android>,
    /// The APKs that Android was asked to install.
    asked: Receiver<Vec<u8>>,
    /// How many questions Android was given, which numbers the last one.
    questions: i32,
    /// The packages that Android was asked to remove.
    removed: Receiver<String>,
}

impl Phone {
    /// Starts the launcher once `set` has said what is deployed and installed, and waits until it
    /// shows what it found.
    fn start(size: Vec2, set: impl FnOnce(&Network, &Android)) -> Self {
        let root = std::env::temp_dir().join(format!(
            "be-launcher-{}-{}",
            std::process::id(),
            std::thread::current()
                .name()
                .unwrap_or("test")
                .replace("::", "-"),
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let network = Arc::new(Network::default());
        let (asking, asked) = channel();
        let (removing, removed) = channel();
        let android = Arc::new(Android {
            root: root.clone(),
            packages: Mutex::default(),
            asked: Mutex::new(asking),
            removed: Mutex::new(removing),
            opened: Mutex::default(),
        });
        network.answer(OPEN, 200, "[]");
        set(&network, &android);
        let (sender, events) = channel();
        let tasks = Tasks::new(root, network.clone(), android.clone(), sender);
        let LauncherProgram {
            document,
            model,
            events,
            ..
        } = LauncherProgram::new(tasks, events);
        let test = DocumentTest::new(document, size);
        test.context().preferences().set_layer(
            beui::PreferenceSource::System,
            beui::PreferenceLayer {
                pointer: Some(beui::MainPointer::Coarse),
                ..beui::PreferenceLayer::EMPTY
            },
        );
        let mut phone = Self {
            test,
            model,
            events,
            network,
            android,
            asked,
            questions: 0,
            removed,
        };
        phone.until(|model| {
            model.listing.get() != Loaded::Loading
                && model.apps.deployed.get() != Loaded::Loading
                && model.apps.standing(App::Host) != apps::Standing::Looking
        });
        phone
    }

    fn hear(&mut self, event: Event) {
        self.model.receive(event);
        self.test.settle();
    }

    /// Hears what the launcher's tasks send until `done`.
    fn until(&mut self, done: impl Fn(Model) -> bool) {
        while !untrack(|| done(self.model)) {
            let event = self.events.recv().expect("the launcher holds the sender");
            self.hear(event);
        }
        self.test.settle();
    }

    /// The APK that Android is asked to install next.
    fn asked(&mut self) -> Vec<u8> {
        self.until(|model| matches!(stage(model), Some(Stage::Installing(_))));
        let apk = self.asked.recv().expect("the phone holds the sender");
        self.number();
        apk
    }

    /// The package that Android is asked to remove next.
    fn removed(&mut self) -> String {
        self.until(|model| matches!(stage(model), Some(Stage::Removing(_))));
        let package = self.removed.recv().expect("the phone holds the sender");
        self.number();
        package
    }

    fn number(&mut self) {
        self.questions += 1;
        self.hear(Event::Apps(apps::Event::Asked(self.questions)));
    }

    /// Hears what came of what Android was asked last.
    fn answer(&mut self, answer: Answer) {
        self.hear(Event::Apps(apps::Event::Answered(self.questions, answer)));
    }

    fn press(&mut self, button: &str) {
        self.test.tap(button);
        self.test.settle();
    }

    /// Hears `heard` as what the build service says now.
    fn told(&mut self, heard: Result<Status, builds::Trouble>) {
        let asked = self.model.builds.times.get_untracked();
        self.hear(Event::Builds(builds::Event::Heard { asked, heard }));
    }

    fn caption(&self, app: App) -> String {
        self.test
            .label(&format!("launcher.{}.caption", app.package()))
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.android.root);
    }
}

fn large(name: &str) -> Download {
    Download {
        name: name.to_owned(),
        size: match name {
            APP_APK => 341_000_000,
            _ => 18_000_000,
        },
        sha256: String::new(),
    }
}

fn status(state: BuildState, log: &str) -> Status {
    Status {
        state,
        position: None,
        manifest: None,
        error: None,
        log: log.to_owned(),
        length: log.len() as u64,
    }
}

/// The build of `apk`, which the CDN then has.
fn published(network: &Network, apk: &[u8]) -> Status {
    let sha256 = sha256(apk);
    network.answer(&file_url(PUBLIC, &sha256), 200, apk);
    Status {
        manifest: Some(Manifest {
            sha256,
            size: large(APP_APK).size,
        }),
        ..status(BuildState::Succeeded, "")
    }
}

/// Commits as GitHub lists them, the newest first.
fn some_commits() -> String {
    let titles = [
        (COMMIT, "fix: a sheet is thrown at the finger's speed"),
        (
            "89abcdef0123456789abcdef0123456789abcdef",
            "feat: the canvas keeps a drag it has begun",
        ),
        (
            "fedcba9876543210fedcba9876543210fedcba98",
            "docs: how a drag is latched",
        ),
    ];
    let commits = titles.map(|(sha, title)| {
        json!({
            "sha": sha,
            "commit": {
                "message": format!("{title}\n\nWhy."),
                "author": { "name": "ada" },
                "committer": { "date": timestamp(now() - DAY) },
            },
        })
    });
    json!(commits).to_string()
}

fn stage(model: Model) -> Option<Stage> {
    model.apps.work.get().map(|work| work.stage)
}

fn button(app: App, what: &str) -> String {
    format!("launcher.{}.{what}", app.package())
}

/// A pull request as GitHub lists it.
fn listed(number: u64, title: &str, draft: bool, labels: &[(&str, &str)]) -> Value {
    let labels: Vec<Value> = labels
        .iter()
        .map(|(name, color)| json!({ "name": name, "color": color }))
        .collect();
    json!({
        "number": number,
        "title": title,
        "state": "open",
        "draft": draft,
        "merged_at": null,
        "user": { "login": "ada", "avatar_url": "https://avatars.githubusercontent.com/u/1" },
        "head": { "ref": format!("ada/{number}"), "sha": format!("{number:040}"), "repo": { "full_name": "blockeditor-org/be3" } },
        "labels": labels,
        "created_at": timestamp(now() - 3 * DAY),
        "updated_at": timestamp(now() - DAY),
        "html_url": format!("https://github.com/blockeditor-org/be3/pull/{number}"),
        "body": "Swiping up a sheet targets a **speed**.\n\n- the spring is stiffer\n- a flick is \
                 heard\n\n```\nlet speed = 1200.0;\n```\n\n> It felt slow\n\n![The sheet](https://github.com/user-attachments/assets/sheet)",
    })
}

fn timestamp(seconds: i64) -> String {
    let date = beui::datetime::Date::from_days(seconds.div_euclid(DAY));
    let time = seconds.rem_euclid(DAY);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        date.year,
        date.month,
        date.day,
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

fn some_pull_requests() -> Vec<u8> {
    json!([
        listed(
            412,
            "Swiping up a sheet goes at the finger's speed",
            false,
            &[("beui", "0e8a16"), ("touch", "d4c5f9")]
        ),
        listed(409, "The canvas keeps a drag it has begun", false, &[]),
        listed(
            398,
            "Find in a text closes with Escape",
            true,
            &[("text", "fbca04")]
        ),
    ])
    .to_string()
    .into_bytes()
}
