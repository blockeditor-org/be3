//! Throwaway: what scrolling, typing, dragging and idling cost a window that draws.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::documents::{NOTES, PARAGRAPH, notes_of};
use crate::measured::drawn;
use crate::{Host, LONG, Settings, longest, server};

const TEXT: &str = "#text.surface";
const FRAME: Duration = Duration::from_micros(16_667);

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let glass = std::env::var("GLASS").unwrap_or_default();
    let mut host = Host::start(settings, "1280x800")?;
    host.signs_in(server)?;
    host.imports("import", settings, NOTES, &notes_of(&[("Long", 100_000 / PARAGRAPH.len()), ("Short", 7)]))?;
    if !glass.is_empty() {
        host.click("Tab \"Settings\"")?;
        host.click("#settings.display")?;
        host.click("#display.glass")?;
        host.click(&format!("ListBoxOption \"{glass}\""))?;
        host.run(&["settle"])?;
        host.click("Tab \"Files\"")?;
    }
    host.click(&format!("TreeItem \"{NOTES}\""))?;
    for name in ["Short", "Long"] {
        host.run(&["click", &format!("TreeItem \"{name}\"")])?;
        host.within(LONG, &["wait", &format!("Tab \"{name}\"")])?;
        host.within(LONG, &["wait", TEXT])?;
        host.within(LONG, &["settle"])?;
    }
    host.run(&["click", TEXT])?;
    if let Ok(out) = std::env::var("SHOT") {
        host.run(&["shot", &out])?;
    }
    let scroll = |by: &'static str| move |_: usize| vec!["scroll".to_owned(), "800,400".to_owned(), by.to_owned()];
    host.moves(None, scroll("30"))?;
    host.moves(Some("scroll"), scroll("30"))?;
    host.moves(None, scroll("-30"))?;
    host.run(&["click", TEXT])?;
    host.letters("warm up the letters ")?;
    host.costs("type", 47, |host| host.letters("call the office about the keys, then buy bread."))?;
    host.within(LONG, &["settle"])?;
    host.costs("caret", 10, |_| {
        std::thread::sleep(Duration::from_secs(10));
        Ok(())
    })?;
    for name in [None, Some("menu")] {
        let menus = |host: &mut Host| {
            for _ in 0..10 {
                host.run(&["click", "Tab \"Long\"", "right"])?;
                host.run(&["key", "Escape"])?;
            }
            Ok(())
        };
        match name {
            Some(name) => host.costs(name, 10, menus)?,
            None => menus(&mut host)?,
        }
    }
    let sizes = |step: usize| {
        let far = (step as f32 / 90.0 * std::f32::consts::TAU).sin() * 100.0;
        vec!["resize".to_owned(), format!("{}x{}", 1280 + far as i32, 800 + far as i32 / 2)]
    };
    host.moves(None, sizes)?;
    host.moves(Some("resize"), sizes)?;
    host.run(&["resize", "1280x800"])?;
    host.within(LONG, &["settle"])?;
    let (x, y, w, h) = host.place("#dock.splitter")?;
    let at = (x + w / 2.0, y + h / 2.0);
    let side = move |step: usize| {
        let far = (step as f32 / 90.0 * std::f32::consts::TAU).sin() * 100.0;
        vec!["move".to_owned(), format!("{:.1},{:.1}", at.0 + far, at.1)]
    };
    for name in [None, Some("splitter")] {
        host.run(&["down", &format!("{},{}", at.0, at.1)])?;
        host.moves(name, side)?;
        host.run(&["up"])?;
    }
    host.unlock("Tab \"Long\"")?;
    let (x, y, w, h) = host.place("Tab \"Long\"")?;
    host.run(&["keydown", "Alt"])?;
    host.run(&["drag", &format!("{},{}", x + w / 2.0, y + h / 2.0), "700,300", "10"])?;
    host.run(&["keyup", "Alt"])?;
    host.within(LONG, &["settle"])?;
    let grip = host.pane_grip("Tab \"Long\"")?;
    let (x, y, w, h) = host.place(&grip)?;
    let at = (x + w / 2.0, y + h / 2.0);
    let round = move |step: usize| {
        let turn = step as f32 / 90.0 * std::f32::consts::TAU;
        vec!["move".to_owned(), format!("{:.1},{:.1}", at.0 + turn.sin() * 120.0, at.1 + (1.0 - turn.cos()) * 60.0)]
    };
    for name in [None, Some("window")] {
        host.run(&["down", &format!("{},{}", at.0, at.1)])?;
        host.moves(name, round)?;
        host.run(&["up"])?;
        host.within(LONG, &["settle"])?;
    }
    if let Ok(out) = std::env::var("SHOT") {
        host.run(&["shot", &format!("{out}.window.png")])?;
    }
    // The text in the floating window, scrolled under the pointer over the middle of it.
    let (x, y, w, h) = host.place(TEXT)?;
    let over = format!("{},{}", x + w / 2.0, y + h / 2.0);
    let in_window = |by: &'static str| {
        let over = over.clone();
        move |_: usize| vec!["scroll".to_owned(), over.clone(), by.to_owned()]
    };
    host.moves(None, in_window("30"))?;
    host.moves(Some("scroll-in-window"), in_window("30"))?;
    host.moves(None, in_window("-30"))?;
    let memory = host.within(LONG, &["--no-settle", "memory"])?;
    for line in memory.lines().filter(|line| line.starts_with("glass") || line.contains("picture")) {
        eprintln!("{line}");
    }
    host.run(&["blur"])?;
    host.within(LONG, &["settle"])?;
    std::thread::sleep(Duration::from_secs(2));
    host.costs("idle", 1, |_| {
        std::thread::sleep(Duration::from_secs(10));
        Ok(())
    })?;
    host.close()
}

impl Host {
    fn moves(&mut self, name: Option<&str>, step: impl Fn(usize) -> Vec<String>) -> Result<(), String> {
        let go = |host: &mut Self| {
            let mut next = Instant::now();
            for at in 1..=90 {
                let words = step(at);
                let words: Vec<&str> = std::iter::once("--no-settle").chain(words.iter().map(String::as_str)).collect();
                host.within(LONG, &words)?;
                next += FRAME;
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
            }
            Ok(())
        };
        match name {
            Some(name) => self.costs(name, 90, go),
            None => go(self),
        }
    }

    fn costs(&mut self, name: &str, times: u32, does: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<(), String> {
        self.within(LONG, &["--no-settle", "frames"])?;
        let before = self.power()?;
        does(self)?;
        let after = self.power()?;
        let frames = self.within(LONG, &["--no-settle", "frames"])?;
        let mut spent = BTreeMap::<&str, Duration>::new();
        for (thread, time) in &after.threads {
            let of = match thread.as_str() {
                "be-host" => "host",
                name if name.starts_with("llvmpipe") => "lavapipe",
                name if name.contains("root") => "root",
                _ => "others",
            };
            *spent.entry(of).or_default() += time.saturating_sub(before.threads.get(thread).copied().unwrap_or_default());
        }
        for (of, spent) in &spent {
            be_tool_bench::time(&format!("{name}.{of}"), *spent / times);
        }
        if std::env::var_os("HOST_BENCH_STEPS").is_some() {
            eprintln!("{name}: {:?}\n{frames}", after.threads.keys().collect::<Vec<_>>());
        }
        be_tool_bench::record(&format!("{name}.frames"), drawn(&frames)? as f64 / f64::from(times), "");
        let longest = longest(&frames, "window").unwrap_or_default();
        be_tool_bench::time(&format!("{name}.longest-frame"), longest);
        Ok(())
    }
}
