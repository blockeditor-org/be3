//! What a process costs the battery: its CPU time and how often it wakes.

use std::collections::BTreeMap;
use std::time::Duration;

/// Of the process `process`, since it started.
pub struct Power {
    pub cpu: Duration,
    /// How often its threads, by name, went to sleep, so also how often they woke.
    pub sleeps: BTreeMap<String, u64>,
}

impl Power {
    pub fn of(process: u32) -> Result<Self, String> {
        Ok(Self {
            cpu: cpu(process).map_err(|error| format!("could not read its CPU time: {error}"))?,
            sleeps: sleeps(process)
                .map_err(|error| format!("could not read how often it woke: {error}"))?,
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
