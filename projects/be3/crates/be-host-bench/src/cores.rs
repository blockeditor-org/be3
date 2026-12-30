use std::os::unix::process::CommandExt;
use std::process::Command;

pub struct Cores {
    server: Option<usize>,
    host: Vec<usize>,
}

impl Cores {
    /// The cores the bench was started with, however often it measures: one that ran before keeps
    /// this process off the server's.
    pub fn split() -> Result<Self, String> {
        static ALLOWED: std::sync::OnceLock<Result<Vec<usize>, String>> =
            std::sync::OnceLock::new();
        let allowed = ALLOWED.get_or_init(allowed).clone()?;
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
