//! What a person who keeps notes does on a phone, by touch, on a screen of a phone's size.

use std::time::Instant;

use crate::documents::{NOTES, note_name, notes};
use crate::{Host, LONG, Settings, server};

pub const SIZE: &str = "390x844";
/// What the phone's own keyboard leaves of it.
const TYPING: &str = "390x520";
const COUNT: usize = 50;
const TEXT: &str = "#text.surface";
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
    let mut host = Host::start(settings, SIZE)?;
    host.signs_in(server)?;
    host.imports("import", settings, NOTES, &notes(COUNT))?;
    let (short, long) = (row(1), row(10));
    host.run(&["tap", &format!("TreeItem \"{NOTES}\"")])?;
    host.wait(&short)?;
    host.run(&["settle"])?;
    for time in ["first", "again"] {
        host.driven().shut()?;
        host.starts(&format!("start, {time}"), &short)?;
    }
    host.twice(
        "scroll the list",
        &UP,
        None,
        &[DOWN, DOWN, STILL, &["wait", &short]],
    )?;
    let closed: &[&[&str]] = &[BACK, &["wait", &short]];
    host.twice("open a note", &["tap", &short], Some(&[TEXT]), closed)?;
    host.twice("open a long note", &["tap", &long], Some(&[TEXT]), closed)?;
    host.run(&["tap", &long])?;
    host.within(LONG, &["wait", TEXT])?;
    host.twice("scroll a note", &UP, None, &[DOWN, DOWN, STILL])?;
    host.run(&["tap", "195,300"])?;
    host.twice(
        "the keyboard comes",
        &["resize", TYPING],
        None,
        &[&["resize", SIZE]],
    )?;
    host.run(&["resize", TYPING])?;
    host.twice("type a letter", &["type", "q"], None, &[])?;
    host.types("type a page", &LINE.repeat(LINES))?;
    host.left_alone("a note, typing in it")?;
    host.run(&["resize", SIZE])?;
    host.twice(
        "back to the list",
        BACK,
        Some(&[&short]),
        &[&["tap", &long], &["wait", TEXT]],
    )?;
    host.run(BACK)?;
    host.wait(&short)?;
    swipes(&mut host)?;
    host.wait(&short)?;
    host.run(&["tap", FILTER])?;
    host.run(&["resize", TYPING])?;
    host.gesture("search for a note", &["type", "note 37"], Some(&[&row(37)]))?;
    host.run(&["key", "ctrl+a", "Delete"])?;
    host.run(&["resize", SIZE])?;
    host.run(&["blur"])?;
    host.run(&["background"])?;
    host.left_alone("put away")?;
    host.gesture("bring it back", &["foreground"], None)?;
    host.run(&["focus"])?;

    server.reachable(false)?;
    host.within(LONG, &["offline"])?;
    let other = row(2);
    host.twice(
        "open a note offline",
        &["tap", &other],
        Some(&[TEXT]),
        closed,
    )?;
    host.run(&["tap", &other])?;
    host.wait(TEXT)?;
    host.run(&["tap", "195,300"])?;
    host.twice("type a letter offline", &["type", "q"], None, &[])?;
    host.left_alone("offline")?;
    server.reachable(true)?;
    host.gesture("come back online", &["network"], None)?;
    host.close()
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

/// Follows a link from one note to another, which makes them two documents of one tab, and swipes
/// between them: first as the app has just started and has not opened the other.
fn swipes(host: &mut Host) -> Result<(), String> {
    let tools = |note| format!("Toolbar \"{} tools\"", note_name(note));
    let (from, to) = (tools(4), tools(3));
    let tree = host.run(&["tree"])?;
    let more = tree
        .lines()
        .skip_while(|line| !line.contains(&row(3)))
        .flat_map(str::split_whitespace)
        .find(|word| word.starts_with("#file-tree.") && word.ends_with(".more"))
        .ok_or("the note's row has no menu")?;
    host.run(&["tap", more])?;
    host.run(&["tap", "MenuItem \"Copy\""])?;
    let copied = host.run(&["clipboard"])?;
    let link = copied
        .split_whitespace()
        .last()
        .ok_or("no link is copied")?;
    host.run(&["tap", &row(4)])?;
    host.wait(TEXT)?;
    host.run(&["tap", "195,300"])?;
    host.run(&["key", "ctrl+End", "Enter"])?;
    host.run(&["type", link])?;
    host.run(&["tap", &format!("Label value=\" {} \"", note_name(3))])?;
    host.run(&["tap", "#text.embed.open"])?;
    host.wait(&to)?;
    host.run(BACK)?;
    host.wait(&from)?;
    host.run(&["settle"])?;
    host.driven().shut()?;
    host.driven().start_again()?;
    host.within(LONG, &["wait", &from])?;
    host.twice(
        "swipe to the next note",
        &NEXT,
        Some(&[&to]),
        &[STILL, BEFORE, STILL, &["wait", &from]],
    )?;
    host.run(BACK).map(drop)
}
