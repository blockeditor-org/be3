//! What a letter costs in a short text and in long ones, typed as fast as a person does.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::documents::{NOTES, PARAGRAPH, notes_of};
use crate::measured::{drawn, metric, steps};
use crate::{Host, LONG, SIZE, Settings, longest, longest_app, server};

const SENTENCE: &str = "call the office about the keys, then buy bread. ";
/// Between a letter and the next.
const EACH: Duration = Duration::from_millis(100);
const TEXT: &str = "#text.surface";
const SIZES: [(&str, usize); 3] = [
    ("Text of 1 KB", 1_000),
    ("Text of 100 KB", 100_000),
    ("Text of 1 MB", 1_000_000),
];

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    host.signs_in(server)?;
    let texts = SIZES.map(|(name, bytes)| (name, bytes / PARAGRAPH.len()));
    host.imports("letters, import", settings, NOTES, &notes_of(&texts))?;
    host.click(&format!("TreeItem \"{NOTES}\""))?;
    for (name, _) in SIZES {
        host.click(&format!("TreeItem \"{name}\""))?;
        host.within(LONG, &["wait", TEXT])?;
        host.within(LONG, &["settle"])?;
        host.run(&["click", TEXT])?;
        // Until its code is compiled and what it opened with is done.
        host.letters(SENTENCE)?;
        host.costs_a_letter(name)?;
    }
    host.close()
}

impl Host {
    fn costs_a_letter(&mut self, name: &str) -> Result<(), String> {
        let name = metric(name);
        self.within(LONG, &["settle"])?;
        self.run(&["frames"])?;
        let before = self.power()?.threads;
        let typed = SENTENCE.repeat(3);
        self.letters(&typed)?;
        let mut spent = BTreeMap::<&str, Duration>::new();
        let after = self.power()?.threads;
        for (thread, time) in &after {
            let of = match thread.as_str() {
                "be-host" | "be3.text" | "be3.stack" => thread,
                _ => "others",
            };
            let was = before.get(thread).copied().unwrap_or_default();
            *spent.entry(of).or_default() += time.saturating_sub(was);
        }
        for (of, spent) in spent {
            be_tool_bench::time(&format!("{name}.{of}"), spent / typed.len() as u32);
        }
        let frames = self.run(&["frames"])?;
        steps(&name, &frames);
        let drawn = drawn(&frames)? as f64 / typed.len() as f64;
        be_tool_bench::record(&format!("{name}.frames"), drawn, "");
        be_tool_bench::time(&format!("{name}.longest-app-step"), longest_app(&frames));
        let longest = longest(&frames, "window")?;
        be_tool_bench::time(&format!("{name}.longest-frame"), longest);
        Ok(())
    }

    pub(crate) fn letters(&mut self, text: &str) -> Result<(), String> {
        let started = Instant::now();
        for (index, letter) in text.chars().enumerate() {
            let due = EACH * index as u32;
            std::thread::sleep(due.saturating_sub(started.elapsed()));
            self.within(LONG, &["--no-settle", "type", &letter.to_string()])?;
        }
        Ok(())
    }
}
