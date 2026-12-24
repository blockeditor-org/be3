//! How soon what a person does shows, in the small and the large blocks of `documents`: each
//! gesture the first time and again, now that its code is warm.

use std::time::{Duration, Instant};

use be_block_keys::RecoveryPhrase;

use crate::documents::{Author, FOLDER, large_and_small};
use crate::{Host, LONG, SHAPE, Settings, longest_app, server};

/// What the large folder holds.
const ITEMS: usize = 5_000;
/// How many lines are pasted into a text.
const PASTED: usize = 1_000;
const CLOSE: &str = "Button \"Close tab\"";
/// A point in the open block, clear of its toolbars.
const INSIDE: &str = "600,500";
const UNDO: &str = "Button \"Undo\"";
/// Between two presses that are not to be a double click.
const APART: &[&str] = &["pause", "1000"];
const FILTER: &str = "SearchInput \"Filter files\"";
const PALETTE: &str = "Dialog \"Command palette\"";
/// The kinds of block opened, as the documents are named, and what shows once one opened.
const KINDS: [(&str, &str); 4] = [
    ("text", "Label value=\"The quick brown"),
    ("canvas", SHAPE),
    ("database", "database-view.column."),
    ("chat", "chat.message."),
];

pub fn measure(settings: &Settings, server: &server::Server) -> Result<(), String> {
    let mut host = Host::start(settings)?;
    let author = host.signs_in(server)?;
    let file = settings.out.join("documents.block");
    std::fs::write(&file, large_and_small(ITEMS, &author)).map_err(|error| error.to_string())?;
    host.click("#file-tree.new")?;
    host.click("MenuItem \"New in My files…\"")?;
    host.wait("#picker.import")?;
    host.gesture(
        "import",
        &["upload", &file.to_string_lossy(), "#picker.import"],
        Some(&[&format!("TreeItem \"{FOLDER}\"")]),
    )?;
    for size in ["Small", "Large"] {
        for (kind, shows) in KINDS {
            let block = format!("{size} {kind}");
            let row = format!("TreeItem \"{block}\"");
            host.twice(
                &format!("open {block}"),
                &["click", &row],
                Some(&[shows]),
                &[&["click", CLOSE], &["wait", "not", shows]],
            )?;
            host.run(&["click", &row])?;
            host.within(LONG, &["wait", shows])?;
            host.inside(&block, kind)?;
            host.twice(
                &format!("resize over {block}"),
                &["resize", "1200x760"],
                None,
                &[&["resize", crate::SIZE]],
            )?;
            host.run(&["click", CLOSE])?;
            host.run(&["wait", "not", shows])?;
        }
        let row = format!("TreeItem \"{size} folder\"");
        host.twice(
            &format!("into {size} folder"),
            &["click", &row],
            Some(&["TreeItem \"Item "]),
            &[&["click", "#file-tree.back"], &["wait", &row]],
        )?;
    }
    host.around()?;
    host.within(LONG, &["settle"])?;
    // What was imported is indexed only as the next start lists it, so this one is closed while it
    // indexes, and the one after shows while it does.
    host.driven().shut()?;
    host.driven().start_again()?;
    host.comes_back()?;
    let started = Instant::now();
    host.driven().shut()?;
    be_tool_bench::time("close-as-it-indexes.closed", started.elapsed());
    let started = Instant::now();
    host.driven().start_again()?;
    host.comes_back()?;
    be_tool_bench::time("restart.shown", started.elapsed());
    host.within(LONG, &["settle"])?;
    be_tool_bench::time("restart.settled", started.elapsed());
    host.close()
}

impl Host {
    /// Signs in to the account of `server` and opens its files, sending nothing till asked.
    pub fn signs_in(&mut self, server: &server::Server) -> Result<Author, String> {
        self.add_account(server, &server.url)?;
        let phrase = self.save_phrase()?.join(" ");
        let phrase = RecoveryPhrase::parse(&phrase).map_err(|error| error.to_string())?;
        self.click("Button \"Personal\"")?;
        self.wait("Pane \"Files\"")?;
        self.run(&["settle"])?;
        self.run(&["hurry", "off"])?;
        Ok(Author {
            account: server.account,
            secret: phrase.secret(),
        })
    }

    /// The CPU time be-host took so far, over all its threads.
    pub fn cpu(&mut self) -> Result<Duration, String> {
        let pid = self.driven().pid().ok_or("be-host has no process")?;
        crate::cores::cpu_of(pid)
    }

    /// Waits for it to show what it did as it closed: the folder, with the canvas open.
    fn comes_back(&mut self) -> Result<(), String> {
        self.within(LONG, &["wait", "TreeItem \"Small text\""])?;
        self.within(LONG, &["wait", KINDS[1].1])?;
        Ok(())
    }

    /// Does `words` twice as the gesture `name`, with `back` after each, untimed.
    fn twice(
        &mut self,
        name: &str,
        words: &[&str],
        shows: Option<&[&str]>,
        back: &[&[&str]],
    ) -> Result<(), String> {
        for time in ["first", "again"] {
            self.gesture(&format!("{name}, {time}"), words, shows)?;
            for words in back {
                self.within(LONG, words)?;
            }
        }
        Ok(())
    }

    /// Does `words` as a person does, and says how long after it what shows first changed, when
    /// it showed `shows`, and when the host settled; how many frames the host ran for it; and the
    /// longest step of an app, which holds up whatever is asked of that app meanwhile.
    pub fn gesture(
        &mut self,
        name: &str,
        words: &[&str],
        shows: Option<&[&str]>,
    ) -> Result<(), String> {
        let name = name.to_lowercase().replace(", ", ".").replace(' ', "-");
        self.within(LONG, &["settle"])?;
        self.run(&["frames"])?;
        let spent = self.cpu()?;
        let started = Instant::now();
        let unsettled: Vec<&str> = std::iter::once("--no-settle")
            .chain(words.iter().copied())
            .collect();
        self.within(LONG, &unsettled)?;
        if let Some(shows) = shows {
            let wait: Vec<&str> = std::iter::once("wait")
                .chain(shows.iter().copied())
                .collect();
            self.within(LONG, &wait)?;
            be_tool_bench::time(&format!("{name}.shown"), started.elapsed());
        }
        self.within(LONG, &["settle"])?;
        be_tool_bench::time(&format!("{name}.settled"), started.elapsed());
        be_tool_bench::time(&format!("{name}.cpu"), self.cpu()?.saturating_sub(spent));
        let frames = self.run(&["frames"])?;
        be_tool_bench::time(
            &format!("{name}.longest-frame"),
            crate::longest(&frames, "window")?,
        );
        be_tool_bench::count(&format!("{name}.frames"), crate::counted(&frames, "window"));
        if std::env::var_os("HOST_BENCH_STEPS").is_some() {
            eprintln!("{name}:\n{frames}");
        }
        let answered = answered(&frames);
        if let Some((count, after)) = answered {
            be_tool_bench::count(&format!("{name}.answered-after-frames"), count);
            be_tool_bench::time(&format!("{name}.answered"), after);
        }
        be_tool_bench::time(&format!("{name}.longest-app-step"), longest_app(&frames));
        Ok(())
    }

    /// What is done in the open block `block`, of the kind `kind`.
    fn inside(&mut self, block: &str, kind: &str) -> Result<(), String> {
        let name = |does: &str| format!("{does} in {block}");
        let scrolled = ["scroll", INSIDE, "300"];
        let back: &[&str] = &["scroll", INSIDE, "-300"];
        self.twice(&name("scroll"), &scrolled, None, &[back])?;
        match kind {
            "text" => {
                self.run(&["click", "#text.surface"])?;
                self.run(&["key", "ctrl+Home"])?;
                self.twice(&name("type"), &["type", "q"], None, &[])?;
                self.twice(&name("undo"), &["key", "ctrl+z"], None, &[])?;
                let start: &[&str] = &["key", "ctrl+Home"];
                self.twice(&name("to the end"), &["key", "ctrl+End"], None, &[start])?;
                self.twice(&name("select all"), &["key", "ctrl+a"], None, &[start])?;
                self.run(&[
                    "clipboard",
                    &"Pasted words, a line of them.\n".repeat(PASTED),
                ])?;
                let undo: &[&str] = &["key", "ctrl+z"];
                self.twice(&name("paste"), &["key", "ctrl+v"], None, &[undo])?;
            }
            "canvas" => {
                let shape = self.shown_id(SHAPE)?;
                // An unfilled shape is held by its outline.
                let outline = format!("{shape}+0,20");
                self.run(&["click", INSIDE])?;
                let escape: &[&str] = &["key", "Escape"];
                self.twice(
                    &name("select"),
                    &["click", &outline],
                    None,
                    &[escape, APART],
                )?;
                self.run(&["click", &outline])?;
                self.run(APART)?;
                let to = format!("{shape}+40,50");
                self.twice(&name("drag"), &["drag", &outline, &to, "6"], None, &[APART])?;
                self.twice(&name("undo"), &["click", UNDO], None, &[])?;
            }
            "database" => {
                self.run(&["click", "#database-view.search"])?;
                self.twice(&name("search"), &["type", "7"], None, &[])?;
                self.run(&["key", "ctrl+a", "Delete"])?;
                let cell = self.shown_id("database-view.cell.3.")?;
                self.run(&["click", &cell])?;
                let field = self.shown_id("database-view.cell-editor.field.")?;
                let edit: &[&str] = &["click", &field];
                self.run(edit)?;
                self.twice(&name("type in a cell"), &["type", "7"], None, &[])?;
                let again: &[&[&str]] = &[edit, &["type", "7"]];
                self.twice(&name("enter a cell"), &["key", "Enter"], None, again)?;
            }
            "chat" => {
                self.run(&["click", "TextInput \"Message\""])?;
                self.twice(&name("type"), &["type", "q"], None, &[])?;
                let again: &[&str] = &["type", "q"];
                self.twice(&name("send"), &["key", "Enter"], None, &[again])?;
                self.run(&["key", "ctrl+a", "Delete"])?;
            }
            _ => unreachable!("{kind} is no kind of `KINDS`"),
        }
        Ok(())
    }

    /// The middle one of the ids shown that start with `prefix`, as a target: a tool bar may cover
    /// the first and the last.
    fn shown_id(&mut self, prefix: &str) -> Result<String, String> {
        let ids = self.run(&["ids"])?;
        let shown: Vec<&str> = ids
            .split_whitespace()
            .filter(|word| word.starts_with(&format!("#{prefix}")))
            .collect();
        shown
            .get(shown.len() / 2)
            .map(|id| (*id).to_owned())
            .ok_or_else(|| format!("no id shown starts with {prefix}"))
    }

    /// What is done outside any block.
    fn around(&mut self) -> Result<(), String> {
        let (text, canvas) = ("Tab \"Large text\"", "Tab \"Large canvas\"");
        for (block, shows) in [("Large text", KINDS[0].1), ("Large canvas", KINDS[1].1)] {
            self.run(&["click", &format!("TreeItem \"{block}\"")])?;
            self.within(LONG, &["wait", shows])?;
        }
        self.twice(
            "switch tabs",
            &["click", text],
            Some(&[KINDS[0].1]),
            &[&["click", canvas], &["wait", KINDS[1].1]],
        )?;
        let files: &[&str] = &["click", "Tab \"Files\""];
        self.twice(
            "open the settings",
            &["click", "Tab \"Settings\""],
            None,
            &[files],
        )?;
        let escape: &[&str] = &["key", "Escape"];
        self.twice(
            "open the palette",
            &["key", "ctrl+shift+p"],
            Some(&[PALETTE]),
            &[escape, &["wait", "not", PALETTE]],
        )?;
        self.run(&["key", "ctrl+shift+p"])?;
        self.run(&["wait", PALETTE])?;
        self.twice("type in the palette", &["type", "s"], None, &[])?;
        self.run(escape)?;
        self.twice(
            "open the new menu",
            &["click", "#file-tree.new"],
            Some(&["MenuItem "]),
            &[escape, &["wait", "not", "MenuItem "]],
        )?;
        self.twice(
            "drag the splitter",
            &["drag", "260,400", "330,400", "10"],
            None,
            &[&["drag", "330,400", "260,400", "10"]],
        )?;
        self.run(&["click", FILTER])?;
        self.twice("filter the files", &["type", "i"], None, &[])?;
        self.run(&["--no-settle", "key", "ctrl+a", "Delete"])
            .map(drop)
    }
}

/// How many frames after input, and how long, what shows first changed, as `drive frames` says.
fn answered(frames: &str) -> Option<(u64, Duration)> {
    let rest = frames
        .lines()
        .find_map(|line| line.strip_prefix("input: what shows changed at most "))?;
    let (count, rest) = rest.split_once(" frames and ")?;
    let (milliseconds, _) = rest.split_once(" ms after it")?;
    Some((
        count.parse().ok()?,
        Duration::from_secs_f64(milliseconds.parse::<f64>().ok()? / 1000.0),
    ))
}
