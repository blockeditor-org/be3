//! What a process costs the battery: its CPU time and how often it wakes.

use std::collections::BTreeMap;
use std::time::Duration;

/// Of the process `process`, since it started.
pub struct Power {
    /// But of the threads that draw where there is no GPU to.
    pub cpu: Duration,
    /// How often its threads, by name, went to sleep, so also how often they woke.
    pub sleeps: BTreeMap<String, u64>,
    /// The CPU time of the threads there now, by name.
    pub threads: BTreeMap<String, Duration>,
}

impl Power {
    pub fn of(process: u32) -> Result<Self, String> {
        let threads = threads(process)
            .map_err(|error| format!("could not read what its threads spent: {error}"))?;
        let draws = threads
            .iter()
            .filter(|(name, _)| name.starts_with("llvmpipe"));
        let draws: Duration = draws.map(|(_, spent)| *spent).sum();
        let cpu = cpu(process).map_err(|error| format!("could not read its CPU time: {error}"))?;
        Ok(Self {
            cpu: cpu.saturating_sub(draws),
            sleeps: sleeps(process)
                .map_err(|error| format!("could not read how often it woke: {error}"))?,
            threads,
        })
    }
}

/// Over every thread, ended ones too.
fn cpu(process: u32) -> std::io::Result<Duration> {
    // unsafe(ffi)
    unsafe {
        let mut clock: libc::clockid_t = 0;
        match libc::clock_getcpuclockid(process as libc::pid_t, &mut clock) {
            0 => {}
            error => return Err(std::io::Error::from_raw_os_error(error)),
        }
        let mut time: libc::timespec = std::mem::zeroed();
        match libc::clock_gettime(clock, &mut time) {
            0 => Ok(Duration::new(time.tv_sec as u64, time.tv_nsec as u32)),
            _ => Err(std::io::Error::last_os_error()),
        }
    }
}

fn sleeps(process: u32) -> std::io::Result<BTreeMap<String, u64>> {
    let mut sleeps = BTreeMap::new();
    for thread in std::fs::read_dir(format!("/proc/{process}/task"))? {
        // A thread may end between being listed and being read.
        let Ok(status) = std::fs::read_to_string(thread?.path().join("status")) else {
            continue;
        };
        let field = |name: &str| {
            status
                .lines()
                .find_map(|line| line.strip_prefix(name))
                .map(str::trim)
        };
        let slept = field("voluntary_ctxt_switches:").and_then(|count| count.parse().ok());
        *sleeps
            .entry(field("Name:").unwrap_or_default().to_owned())
            .or_default() += slept.unwrap_or(0);
    }
    Ok(sleeps)
}

fn threads(process: u32) -> std::io::Result<BTreeMap<String, Duration>> {
    let mut threads = BTreeMap::<String, Duration>::new();
    for thread in std::fs::read_dir(format!("/proc/{process}/task"))? {
        let path = thread?.path();
        // A thread may end between being listed and being read.
        let read = |file: &str| std::fs::read_to_string(path.join(file)).ok();
        let (Some(name), Some(spent)) = (read("comm"), read("schedstat")) else {
            continue;
        };
        let spent = spent.split(' ').next().and_then(|spent| spent.parse().ok());
        *threads.entry(name.trim().to_owned()).or_default() +=
            Duration::from_nanos(spent.unwrap_or(0));
    }
    Ok(threads)
}
