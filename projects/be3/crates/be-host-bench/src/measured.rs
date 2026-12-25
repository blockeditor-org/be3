//! What a scenario measures of what a person does, and of being left alone.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::power::Power;
use crate::{Host, LONG, longest, longest_app};

/// How often a wait for something to show looks whether its app stopped.
const LOOKS: Duration = Duration::from_secs(10);
/// What stands where an app stays closed (be-sdk-root's `Stops`).
const STAYS_CLOSED: &str = " times showing this: ";

/// How long after a gesture settled what it cost is counted for: keeping an edit and sending it
/// follow what shows.
const FOLLOWS: Duration = Duration::from_secs(1);
/// How long the app is left alone.
const ALONE: Duration = Duration::from_secs(60);

impl Host {
    /// Does `words` twice as the gesture `name`, with `back` after each, untimed.
    pub fn twice(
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
    /// it showed `shows`, and when the host settled; then, `FOLLOWS` later, the longest step of
    /// an app, which holds up whatever is asked of that app meanwhile, and what it cost: the frames
    /// drawn, the longest of them, and the CPU time.
    pub fn gesture(
        &mut self,
        name: &str,
        words: &[&str],
        shows: Option<&[&str]>,
    ) -> Result<(), String> {
        let before = self.begins()?;
        let started = Instant::now();
        let unsettled: Vec<&str> = std::iter::once("--no-settle")
            .chain(words.iter().copied())
            .collect();
        self.within(LONG, &unsettled)?;
        let mut shown = None;
        if let Some(shows) = shows {
            self.waits_for(shows)?;
            shown = Some(started.elapsed());
        }
        self.measured(name, started, shown, before)
    }

    /// Waits until `shows` shows, or an app stays closed for stopping too often.
    fn waits_for(&mut self, shows: &[&str]) -> Result<(), String> {
        let wait: Vec<&str> = std::iter::once("wait")
            .chain(shows.iter().copied())
            .collect();
        let until = Instant::now() + LONG;
        loop {
            let Err(why) = self.within(LOOKS, &wait) else {
                return Ok(());
            };
            let tree = self.run(&["tree"])?;
            if let Some(stopped) = tree.lines().find(|line| line.contains(STAYS_CLOSED)) {
                return Err(stopped.trim().to_owned());
            }
            if Instant::now() > until {
                return Err(why);
            }
        }
    }

    /// Settles, for a gesture to begin, and says the CPU time spent until then.
    pub fn begins(&mut self) -> Result<Duration, String> {
        self.within(LONG, &["settle"])?;
        self.run(&["frames"])?;
        Ok(self.power()?.cpu)
    }

    /// Reports the gesture `name`, begun at `started` with `spent` of CPU time behind it, and which
    /// showed what was asked for `shown` after that.
    pub fn measured(
        &mut self,
        name: &str,
        started: Instant,
        shown: Option<Duration>,
        spent: Duration,
    ) -> Result<(), String> {
        let name = metric(name);
        if let Some(shown) = shown {
            be_tool_bench::time(&format!("{name}.shown"), shown);
        }
        self.within(LONG, &["settle"])?;
        be_tool_bench::time(&format!("{name}.settled"), started.elapsed());
        std::thread::sleep(FOLLOWS);
        let cpu = self.power()?.cpu - spent;
        let frames = self.run(&["frames"])?;
        if let Some((count, after)) = answered(&frames) {
            be_tool_bench::count(&format!("{name}.answered-after-frames"), count);
            be_tool_bench::time(&format!("{name}.answered"), after);
        }
        be_tool_bench::time(&format!("{name}.longest-app-step"), longest_app(&frames));
        be_tool_bench::count(&format!("{name}.frames"), drawn(&frames)?);
        be_tool_bench::time(
            &format!("{name}.longest-frame"),
            longest(&frames, "window")?,
        );
        be_tool_bench::time(&format!("{name}.cpu"), cpu);
        steps(&name, &frames);
        Ok(())
    }

    /// Leaves the app alone as it is, showing what `name` says, and says what that costs.
    pub fn left_alone(&mut self, name: &str) -> Result<(), String> {
        let name = metric(name);
        self.within(LONG, &["settle"])?;
        self.run(&["frames"])?;
        let before = self.power()?;
        std::thread::sleep(ALONE);
        let after = self.power()?;
        let frames = self.run(&["frames"])?;
        let woke: BTreeMap<&String, u64> = after
            .sleeps
            .iter()
            .map(|(thread, sleeps)| {
                let before = before.sleeps.get(thread).copied().unwrap_or(0);
                (thread, sleeps.saturating_sub(before))
            })
            .filter(|(_, woke)| *woke > 0)
            .collect();
        eprintln!("{name}, left alone, woke {woke:?}");
        steps(&name, &frames);
        be_tool_bench::count(&format!("{name}.alone.wakeups"), woke.values().sum());
        be_tool_bench::count(&format!("{name}.alone.frames"), drawn(&frames)?);
        be_tool_bench::time(&format!("{name}.alone.cpu"), after.cpu - before.cpu);
        Ok(())
    }

    fn power(&mut self) -> Result<Power, String> {
        let process = self.driven().process();
        Power::of(process.ok_or("the host is no process of its own")?)
    }
}

/// Prints who took a step for `name`, and how many, when asked (`HOST_BENCH_STEPS`).
fn steps(name: &str, frames: &str) {
    if std::env::var_os("HOST_BENCH_STEPS").is_some() {
        eprintln!("{name}:\n{frames}");
    }
}

pub fn metric(name: &str) -> String {
    name.to_lowercase().replace(", ", ".").replace(' ', "-")
}

/// How many frames the window drew, as `drive frames` says.
fn drawn(frames: &str) -> Result<u64, String> {
    frames
        .lines()
        .find_map(|line| {
            line.strip_prefix("window: ")?
                .split(' ')
                .next()?
                .parse()
                .ok()
        })
        .ok_or_else(|| format!("frames names no frames of the window:\n{frames}"))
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
