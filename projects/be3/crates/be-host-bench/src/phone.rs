//! What a person who keeps notes does on a phone, by touch, on a screen of a phone's size.

use std::time::Instant;

use crate::documents::{NOTES, note_name, notes};
use crate::{Host, LONG, Settings, server};

pub const SIZE: &str = "390x844";
/// What the phone's own keyboard leaves of it.
const TYPING: &str = "390x520";
const COUNT: usize = 50;
const TEXT: &str = "#text.surface";
const FILES: &str = "195,500";
const CANVAS: &str = "Canvas";
const CANVAS_SURFACE: &str = "#infinite-canvas.canvas";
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
    host.run(&["tap", "TreeItem \"My files\""])?;
    host.wait("#dock.back")?;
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
    let next = format!("Toolbar \"{} tools\"", note_name(3));
    let other = note_name(3);
    let copied = link(&mut host, &other)?;
    swipes(
        &mut host,
        "swipe to the next note",
        4,
        &other,
        &copied,
        &next,
    )?;
    host.wait(&short)?;
    let new = host.files_button("new")?;
    host.run(&["tap", &new])?;
    host.run(&["tap", &format!("Button \"{CANVAS}")])?;
    host.within(LONG, &["wait", CANVAS_SURFACE])?;
    host.run(BACK)?;
    host.wait(&short)?;
    // The files list it last, after the notes.
    host.run(&["scroll", FILES, "9000"])?;
    host.wait(&format!("TreeItem \"{CANVAS}\""))?;
    let copied = link(&mut host, CANVAS)?;
    host.run(&["scroll", FILES, "-9000"])?;
    let name = "swipe to a canvas";
    swipes(&mut host, name, 5, CANVAS, &copied, CANVAS_SURFACE)?;
    host.wait(&short)?;
    host.run(&["tap", "#file-tree.search"])?;
    host.wait("#picker.search")?;
    host.run(&["tap", "#picker.search"])?;
    host.run(&["resize", TYPING])?;
    let found = format!("ListBoxOption \"{}", note_name(37));
    host.gesture("search for a note", &["type", "note 37"], Some(&[&found]))?;
    host.run(&["resize", SIZE])?;
    host.run(BACK)?;
    host.wait(&short)?;
    host.run(&["blur"])?;
    host.run(&["background"])?;
    host.left_alone("put away")?;
    host.gesture("bring it back", &["foreground"], None)?;
    host.run(&["focus"])?;

    // A canvas of the note's own, on an empty line where the note is pressed.
    host.run(&["tap", &long])?;
    host.wait(TEXT)?;
    host.run(&["tap", "195,300"])?;
    host.run(&["key", "Enter", "Enter", "Up"])?;
    host.run(&["tap", "#text.insert-block"])?;
    host.run(&["tap", &format!("ListBoxOption \"{CANVAS}, Lost")])?;
    let embedded = "#text.embed.0";
    host.within(LONG, &["wait", embedded])?;
    host.within(LONG, &["settle"])?;
    host.run(BACK)?;
    host.wait(&long)?;
    host.run(&["tap", &long])?;
    host.within(LONG, &["wait", embedded])?;
    host.run(STILL)?;
    let name = "scroll a note with a canvas";
    host.twice(name, &UP, None, &[DOWN, DOWN, STILL])?;
    host.run(BACK)?;
    host.wait(&short)?;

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
    host.run(&["tap", "#text.embed.0.open"])?;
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
    host.run(&["tap", "#file-tree.more"])?;
    host.run(&["tap", "#file-tree.copy"])?;
    let copied = host.run(&["clipboard"])?;
    let link = copied
        .split_whitespace()
        .last()
        .ok_or("no link is copied")?;
    Ok(link.to_owned())
}
