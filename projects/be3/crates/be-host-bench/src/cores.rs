use std::os::unix::process::CommandExt;
use std::process::Command;

pub struct Cores {
    server: Option<usize>,
    host: Vec<usize>,
}

impl Cores {
    pub fn split() -> Result<Self, String> {
        let allowed = allowed()?;
        Ok(match allowed.split_last() {
            Some((server, host)) if !host.is_empty() => Self {
                server: Some(*server),
                host: host.to_vec(),
            },
            _ => Self {
                server: None,
                host: allowed,
            },
        })
    }

    pub fn describe(&self) -> String {
        match self.server {
            Some(server) => format!(
                "the server and its network on core {server}, be-host and the bench on cores {:?}",
                self.host
            ),
            None => "one core, shared by the server, be-host and the bench".to_owned(),
        }
    }

    pub fn keep_to_app(&self) -> Result<(), String> {
        match self.server {
            Some(_) => pin(&self.host)
                .map_err(|error| format!("could not pin to {:?}: {error}", self.host)),
            None => Ok(()),
        }
    }

    pub fn keep_to_server(&self, command: &mut Command) {
        let Some(server) = self.server else {
            return;
        };
        // unsafe(ffi)
        unsafe {
            command.pre_exec(move || pin(&[server]));
        }
    }
}

fn allowed() -> Result<Vec<usize>, String> {
    // unsafe(ffi)
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        if libc::sched_getaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &mut set) != 0 {
            return Err(format!(
                "could not read which cores the bench may use: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok((0..libc::CPU_SETSIZE as usize)
            .filter(|core| libc::CPU_ISSET(*core, &set))
            .collect())
    }
}

fn pin(cores: &[usize]) -> std::io::Result<()> {
    // unsafe(ffi)
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for core in cores {
            libc::CPU_SET(*core, &mut set);
        }
        match libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        }
    }
}

/// The CPU time the process `pid` took so far, over all its threads, those that ended too.
pub fn cpu_of(pid: u32) -> Result<std::time::Duration, String> {
    let failed = || {
        format!(
            "could not read the CPU time of {pid}: {}",
            std::io::Error::last_os_error()
        )
    };
    // unsafe(ffi)
    unsafe {
        let mut clock: libc::clockid_t = 0;
        if libc::clock_getcpuclockid(pid as libc::pid_t, &mut clock) != 0 {
            return Err(failed());
        }
        let mut time: libc::timespec = std::mem::zeroed();
        if libc::clock_gettime(clock, &mut time) != 0 {
            return Err(failed());
        }
        Ok(std::time::Duration::new(
            time.tv_sec as u64,
            time.tv_nsec as u32,
        ))
    }
}
