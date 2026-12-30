use beui::Color32;
use serde_json::Value;

use crate::markdown::{self, Block, blocks};
use crate::net::{Http, get};
use crate::pictures::githubs;
use crate::time::parse_timestamp;

const API: &str = "https://api.github.com/repos/blockeditor-org/be3";
/// What git asks for the repository's branches, which counts as no request to the API.
const REFS: &str = "https://github.com/blockeditor-org/be3.git/info/refs?service=git-upload-pack";
const REPOSITORY: &str = "blockeditor-org/be3";
const PAGE_SIZE: usize = 100;
const TIMELINE_PAGES: usize = 5;
const LABEL_FALLBACK: Color32 = Color32::from_rgb(110, 118, 129);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Filter {
    Open,
    Closed,
}

impl Filter {
    fn query(self) -> &'static str {
        match self {
            Filter::Open => "open",
            Filter::Closed => "closed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Open,
    Draft,
    Merged,
    Closed,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Label {
    pub(crate) name: String,
    pub(crate) color: Color32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Person {
    pub(crate) login: String,
    pub(crate) avatar: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PullRequest {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) state: State,
    pub(crate) author: Person,
    pub(crate) branch: String,
    /// The commit at its head.
    pub(crate) head: String,
    /// Whether its branch is in a fork, whose commits are not built.
    pub(crate) fork: bool,
    pub(crate) labels: Vec<Label>,
    pub(crate) created: i64,
    pub(crate) updated: i64,
    pub(crate) url: String,
    pub(crate) body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Commit {
    pub(crate) sha: String,
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) when: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    Neutral,
    Approved,
    ChangesRequested,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct InlineComment {
    pub(crate) author: String,
    pub(crate) location: String,
    pub(crate) body: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Entry {
    Comment {
        author: Person,
        verb: String,
        tone: Tone,
        when: i64,
        url: String,
        body: Vec<Block>,
        inline: Vec<InlineComment>,
    },
    Commit {
        sha: String,
        message: String,
    },
    Event {
        actor: String,
        text: String,
        when: i64,
    },
    /// GitHub has more of the conversation, at this address.
    More(String),
}

pub(crate) fn timeline_images(entries: &[Entry]) -> Vec<String> {
    let mut found = Vec::new();
    for entry in entries {
        if let Entry::Comment { body, inline, .. } = entry {
            markdown::images(body, &mut found);
            for comment in inline {
                markdown::images(&comment.body, &mut found);
            }
        }
    }
    found.retain(|url| githubs(url).is_some());
    found
}

pub(crate) fn pull_requests(http: &dyn Http, filter: Filter) -> Result<Vec<PullRequest>, String> {
    let listed = api(
        http,
        &format!(
            "pulls?state={}&sort=updated&direction=desc&per_page={PAGE_SIZE}",
            filter.query()
        ),
    )?;
    Ok(parse_pull_requests(&listed))
}

/// The names of the repository's branches.
pub(crate) fn branches(http: &dyn Http) -> Result<Vec<String>, String> {
    let (status, body) = get(http, REFS, &[])?;
    if status != 200 {
        return Err(format!("GitHub answered {status}."));
    }
    // Lines of git's protocol, each `LENGTH SHA NAME` but for the first, which goes on to say what
    // the server can do.
    let lines = String::from_utf8_lossy(&body);
    let names = lines
        .lines()
        .filter_map(|line| line.split_once(" refs/heads/"));
    Ok(names.map(|(_, name)| name.to_owned()).collect())
}

/// The newest commits of `reference`, a branch or a commit's hash.
pub(crate) fn commits(http: &dyn Http, reference: &str) -> Result<Vec<Commit>, String> {
    let sha = escaped(reference);
    let listed = api(http, &format!("commits?sha={sha}&per_page=50"))?;
    let listed = listed.as_array().map_or(&[][..], Vec::as_slice);
    let commits = listed.iter().map(|commit| Commit {
        sha: text(&commit["sha"]),
        title: first_line(&commit["commit"]["message"]),
        author: text(&commit["commit"]["author"]["name"]),
        when: time(&commit["commit"]["committer"]["date"]),
    });
    Ok(commits.collect())
}

fn escaped(text: &str) -> String {
    let mut escaped = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => {
                escaped.push(byte.into());
            }
            _ => escaped.push_str(&format!("%{byte:02X}")),
        }
    }
    escaped
}

pub(crate) fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

pub(crate) fn timeline(http: &dyn Http, pull_request: &PullRequest) -> Result<Vec<Entry>, String> {
    let number = pull_request.number;
    let mut events = Vec::new();
    let mut more = false;
    for page in 1..=TIMELINE_PAGES {
        let listed = api(
            http,
            &format!("issues/{number}/timeline?per_page={PAGE_SIZE}&page={page}"),
        )?;
        let listed = listed.as_array().cloned().unwrap_or_default();
        more = listed.len() == PAGE_SIZE;
        events.extend(listed);
        if !more {
            break;
        }
    }
    let review_comments = api(
        http,
        &format!("pulls/{number}/comments?per_page={PAGE_SIZE}"),
    )?;
    let review_comments = review_comments.as_array().map_or(&[][..], Vec::as_slice);
    let mut entries = parse_timeline(pull_request, &events, review_comments);
    if more || review_comments.len() == PAGE_SIZE {
        entries.push(Entry::More(pull_request.url.clone()));
    }
    Ok(entries)
}

/// Asks GitHub as nobody, which it answers 60 times an hour.
fn api(http: &dyn Http, path: &str) -> Result<Value, String> {
    let url = format!("{API}/{path}");
    let (status, body) = get(http, &url, &[("Accept", "application/vnd.github+json")])?;
    if status == 200 {
        return serde_json::from_slice(&body).map_err(|error| format!("GitHub sent back {error}."));
    }
    let message = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|body| body["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| String::from_utf8_lossy(&body).trim().to_owned());
    if message.contains("API rate limit exceeded") {
        return Err(
            "GitHub answers 60 requests an hour, and they are used up. Try again \
                    within the hour."
                .to_owned(),
        );
    }
    Err(format!("GitHub answered {status}: {message}"))
}

pub(crate) fn parse_pull_requests(listed: &Value) -> Vec<PullRequest> {
    listed
        .as_array()
        .map(|listed| {
            listed
                .iter()
                .filter_map(|entry| parse_pull_request(entry))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_pull_request(entry: &Value) -> Option<PullRequest> {
    let state = if !entry["merged_at"].is_null() {
        State::Merged
    } else if entry["state"] == "closed" {
        State::Closed
    } else if entry["draft"] == true {
        State::Draft
    } else {
        State::Open
    };
    Some(PullRequest {
        number: entry["number"].as_u64()?,
        title: text(&entry["title"]),
        state,
        author: person(&entry["user"]),
        branch: text(&entry["head"]["ref"]),
        head: text(&entry["head"]["sha"]),
        fork: entry["head"]["repo"]["full_name"] != REPOSITORY,
        labels: entry["labels"]
            .as_array()
            .map(|labels| {
                labels
                    .iter()
                    .map(|label| Label {
                        name: text(&label["name"]),
                        color: hex_color(label["color"].as_str().unwrap_or_default()),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        created: time(&entry["created_at"]),
        updated: time(&entry["updated_at"]),
        url: text(&entry["html_url"]),
        body: text(&entry["body"]),
    })
}

pub(crate) fn parse_timeline(
    pull_request: &PullRequest,
    events: &[Value],
    review_comments: &[Value],
) -> Vec<Entry> {
    let description = if pull_request.body.trim().is_empty() {
        vec![Block::Paragraph("No description provided.".to_owned())]
    } else {
        blocks(&pull_request.body)
    };
    let mut entries = vec![Entry::Comment {
        author: pull_request.author.clone(),
        verb: "opened this pull request".to_owned(),
        tone: Tone::Neutral,
        when: pull_request.created,
        url: pull_request.url.clone(),
        body: description,
        inline: Vec::new(),
    }];
    entries.extend(
        events
            .iter()
            .filter_map(|event| parse_event(event, review_comments)),
    );
    entries
}

fn parse_event(event: &Value, review_comments: &[Value]) -> Option<Entry> {
    let actor = event["actor"]["login"]
        .as_str()
        .or_else(|| event["user"]["login"].as_str())
        .unwrap_or("someone")
        .to_owned();
    let when = time(&event["created_at"]);
    let happened = |text: String| {
        Some(Entry::Event {
            actor: actor.clone(),
            text,
            when,
        })
    };
    match event["event"].as_str()? {
        "commented" => Some(Entry::Comment {
            author: person(&event["user"]),
            verb: "commented".to_owned(),
            tone: Tone::Neutral,
            when,
            url: text(&event["html_url"]),
            body: blocks(&text(&event["body"])),
            inline: Vec::new(),
        }),
        "reviewed" => {
            let (verb, tone) = match event["state"].as_str().unwrap_or_default() {
                "approved" | "APPROVED" => ("approved these changes", Tone::Approved),
                "changes_requested" | "CHANGES_REQUESTED" => {
                    ("requested changes", Tone::ChangesRequested)
                }
                "dismissed" | "DISMISSED" => ("left a dismissed review", Tone::Neutral),
                _ => ("reviewed", Tone::Neutral),
            };
            let id = event["id"].as_u64();
            let inline: Vec<InlineComment> = review_comments
                .iter()
                .filter(|comment| id.is_some() && comment["pull_request_review_id"].as_u64() == id)
                .map(inline_comment)
                .collect();
            let body = blocks(&text(&event["body"]));
            if body.is_empty() && inline.is_empty() && tone == Tone::Neutral {
                return None;
            }
            Some(Entry::Comment {
                author: person(&event["user"]),
                verb: verb.to_owned(),
                tone,
                when: time(&event["submitted_at"]),
                url: text(&event["html_url"]),
                body,
                inline,
            })
        }
        "committed" => Some(Entry::Commit {
            sha: text(&event["sha"]),
            message: first_line(&event["message"]),
        }),
        "labeled" => happened(format!("added the {} label", text(&event["label"]["name"]))),
        "unlabeled" => happened(format!(
            "removed the {} label",
            text(&event["label"]["name"])
        )),
        "merged" => happened("merged this pull request".to_owned()),
        "closed" => happened("closed this pull request".to_owned()),
        "reopened" => happened("reopened this pull request".to_owned()),
        "head_ref_force_pushed" => happened("force-pushed the branch".to_owned()),
        "head_ref_deleted" => happened("deleted the branch".to_owned()),
        "head_ref_restored" => happened("restored the branch".to_owned()),
        "ready_for_review" => happened("marked this pull request as ready for review".to_owned()),
        "convert_to_draft" => happened("marked this pull request as a draft".to_owned()),
        "review_requested" => {
            let reviewer = event["requested_reviewer"]["login"]
                .as_str()
                .or_else(|| event["requested_team"]["name"].as_str())
                .unwrap_or("someone");
            happened(format!("requested a review from {reviewer}"))
        }
        "assigned" => happened(format!("assigned {}", text(&event["assignee"]["login"]))),
        "renamed" => happened(format!(
            "changed the title from \"{}\" to \"{}\"",
            text(&event["rename"]["from"]),
            text(&event["rename"]["to"])
        )),
        "cross-referenced" => {
            let source = &event["source"]["issue"];
            happened(format!(
                "mentioned this in #{} {}",
                source["number"].as_u64().unwrap_or_default(),
                text(&source["title"])
            ))
        }
        _ => None,
    }
}

fn inline_comment(comment: &Value) -> InlineComment {
    let path = text(&comment["path"]);
    let location = match comment["line"]
        .as_u64()
        .or_else(|| comment["original_line"].as_u64())
    {
        Some(line) => format!("{path}:{line}"),
        None => path,
    };
    InlineComment {
        author: text(&comment["user"]["login"]),
        location,
        body: blocks(&text(&comment["body"])),
    }
}

fn person(user: &Value) -> Person {
    Person {
        login: user["login"].as_str().unwrap_or("ghost").to_owned(),
        avatar: text(&user["avatar_url"]),
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn first_line(value: &Value) -> String {
    let text = text(value);
    text.lines().next().unwrap_or_default().to_owned()
}

fn time(value: &Value) -> i64 {
    value.as_str().and_then(parse_timestamp).unwrap_or_default()
}

pub(crate) fn hex_color(hex: &str) -> Color32 {
    let channel = |range: std::ops::Range<usize>| {
        hex.get(range)
            .and_then(|digits| u8::from_str_radix(digits, 16).ok())
    };
    match (channel(0..2), channel(2..4), channel(4..6)) {
        (Some(red), Some(green), Some(blue)) if hex.len() == 6 => {
            Color32::from_rgb(red, green, blue)
        }
        _ => LABEL_FALLBACK,
    }
}
