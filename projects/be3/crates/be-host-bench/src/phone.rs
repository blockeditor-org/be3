//! What a person who keeps notes does on a phone, by touch, on a screen of a phone's size.

#[allow(unused_imports)]
use std::time::Instant;

use crate::documents::{NOTES, note_name, notes};
use crate::{Host, LONG, Settings, server};

pub const SIZE: &str = "390x844";
/// What the phone's own keyboard leaves of it.
const TYPING: &str = "390x520";
const COUNT: usize = 50;
const COUNTED: usize = 1000;
const TEXT: &str = "#text.surface";
const FILES: &str = "195,500";
const CANVAS: &str = "Canvas";
const CANVAS_SURFACE: &str = "#infinite-canvas.canvas";
const FILTER: &str = "SearchInput \"Filter files\"";
const LINE: &str = "Call the office about the keys, then buy bread.\n";
/// How many lines fill the page.
const LINES: usize = 20;
const UP: [&str; 3] = ["swipe", "195,600", "195,200"];
const DOWN: &[&str] = &["swipe", "195,200", "195,600"];
/// Until what a swipe left gliding is still: a tap on it meanwhile only stops it.
const STILL: &[&str] = &["pause", "5000"];
const BACK: &[&str] = &["back"];
/// Along the bar's title, to the next document of the tab and to the one before.
const NEXT: [&str; 3] = ["swipe", "260,37", "80,37"];
const BEFORE: &[&str] = &["swipe", "80,37", "260,37"];

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let count: usize = std::env::var("N").ok().and_then(|n| n.parse().ok()).unwrap_or(COUNTED);
    let mut host = Host::start(settings, SIZE)?;
    host.signs_in(server)?;
    host.imports("import", settings, NOTES, &notes(count))?;
    host.run(&["tap", &format!("TreeItem \"{NOTES}\"")])?;
    host.within(LONG, &["wait", &row(1)])?;
    host.within(LONG, &["settle"])?;
    for _ in 0..2 {
        host.driven().shut()?;
        host.driven().start_again()?;
        host.within(LONG, &["wait", &row(1)])?;
        for _ in 0..4 {
            host.run(&["tap", "#file-tree.new"])?;
            host.within(LONG, &["wait", "#picker.search"])?;
            host.within(LONG, &["settle"])?;
            host.run(&["key", "Escape"])?;
            host.run(&["wait", "not", "#picker.search"])?;
        }
    }
    Err("measured".to_owned())
}

fn row(note: usize) -> String {
    format!("TreeItem \"{}\"", note_name(note))
}

impl Host {
    /// Types `text` as the gesture `name`, a word at a time as a phone's keyboard hands them over.
    fn types(&mut self, name: &str, text: &str) -> Result<(), String> {
        let before = self.begins()?;
        let started = Instant::now();
        for word in text.split_inclusive(' ') {
            self.run(&["type", word])?;
        }
        self.measured(name, started, None, before)
    }

    /// Starts it again on what it kept as the gesture `name`, done once it shows `shows`.
    fn starts(&mut self, name: &str, shows: &str) -> Result<(), String> {
        let started = Instant::now();
        self.driven().start_again()?;
        self.within(LONG, &["wait", shows])?;
        let shown = started.elapsed();
        self.run(&["--no-settle", "hurry", "off"])?;
        self.measured(name, started, Some(shown), Default::default())
    }
}

/// Follows a link in the note `from` to `other`, which makes them two documents of one tab, and
/// swipes between them as the gesture `name`, done once it finds `shows`: first as the app has just
/// started and has not opened the other, nor started its app if that is another.
fn swipes(
    host: &mut Host,
    name: &str,
    from: usize,
    other: &str,
    link: &str,
    shows: &str,
) -> Result<(), String> {
    let tools = format!("Toolbar \"{} tools\"", note_name(from));
    host.run(&["tap", &row(from)])?;
    host.wait(TEXT)?;
    host.run(&["tap", "195,300"])?;
    host.run(&["key", "ctrl+End", "Enter"])?;
    host.run(&["type", link])?;
    host.run(&["tap", &format!("Label value=\" {other} \"")])?;
    host.run(&["tap", "#text.embed.open"])?;
    host.wait(shows)?;
    host.run(BACK)?;
    host.wait(&tools)?;
    host.run(&["settle"])?;
    host.driven().shut()?;
    host.driven().start_again()?;
    host.within(LONG, &["wait", &tools])?;
    let again: &[&[&str]] = &[STILL, BEFORE, STILL, &["wait", &tools]];
    host.twice(name, &NEXT, Some(&[shows]), again)?;
    host.run(BACK).map(drop)
}

/// Copies the link to what the files list as `name`.
fn link(host: &mut Host, name: &str) -> Result<String, String> {
    let tree = host.run(&["tree"])?;
    let more = tree
        .lines()
        .skip_while(|line| !line.contains(&format!("TreeItem \"{name}\"")))
        .flat_map(str::split_whitespace)
        .find(|word| word.starts_with("#file-tree.") && word.ends_with(".more"))
        .ok_or("the row has no menu")?;
    host.run(&["tap", more])?;
    host.run(&["tap", "MenuItem \"Copy\""])?;
    let copied = host.run(&["clipboard"])?;
    let link = copied
        .split_whitespace()
        .last()
        .ok_or("no link is copied")?;
    Ok(link.to_owned())
}
