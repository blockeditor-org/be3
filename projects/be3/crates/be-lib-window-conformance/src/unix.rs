//! The steps every platform on a Unix desktop hears from the system alike, whichever draws its
//! window: what opens links, the time zone, a second start and the signal that stops the program.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;

use be_lib_window_services::instance::{self, Claim};
use be_lib_window_system::opened::OpenedWith;

use crate::{OPENED, PATIENCE, Record, Step};

/// Runs `test`, the test that calls this, in a process of its own, as the steps change what a
/// process has one of. Call nothing else in the test.
pub fn in_a_process_of_its_own(test: impl FnOnce()) {
    const CHILD: &str = "BE_WINDOW_CONFORMANCE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        return test();
    }
    let name = std::thread::current().name().expect("a test's").to_owned();
    let ran = Command::new(std::env::current_exe().expect("the tests' program"))
        .args([&name, "--exact", "--nocapture"])
        .env(CHILD, "1")
        .status()
        .expect("it starts");
    assert!(ran.success(), "{name} in a process of its own: {ran}");
}

/// The system as the suite changes it, in a process of the test's own.
pub struct System {
    dir: PathBuf,
}

impl System {
    /// Links open in a program that says which, the time is UTC, and the program runs once. Before
    /// the platform starts, as it changes the environment.
    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("be-conformance-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let opener = dir.join("xdg-open");
        let script = "#!/bin/sh\nprintf %s \"$1\" > \"$0.opened\"\n";
        std::fs::write(&opener, script).expect("the program that opens links");
        let executable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&opener, executable).expect("it may run");
        let pipe = dir.join("xdg-open.opened");
        let path = CString::new(pipe.as_os_str().as_bytes()).expect("a path");
        // SAFETY: `path` is a C string that outlives the call.
        // unsafe(ffi)
        let made = unsafe { libc::mkfifo(path.as_ptr(), 0o600) };
        assert_eq!(made, 0, "the pipe it says so through");
        let path = std::env::var("PATH").unwrap_or_default();
        // unsafe(env)
        unsafe {
            std::env::set_var("PATH", format!("{}:{path}", dir.display()));
            std::env::set_var("TZ", "UTC0");
        }
        match instance::claim(&dir) {
            Ok(Claim::First(instance)) => instance.serve(),
            _ => panic!("the first start claims the directory"),
        }
        Self { dir }
    }

    /// Does `step`, if it is one of the system's.
    pub fn put(&self, record: &Record, step: Step) -> bool {
        match step {
            Step::OpenLink => {
                record.open_link();
                record.opened(self.opened());
            }
            Step::TimeZone { seconds, .. } => {
                // POSIX counts the other way round, from the local time to UTC.
                let (sign, behind) = match seconds < 0 {
                    true => ("", -seconds),
                    false => ("-", seconds),
                };
                let zone = format!("<suite>{sign}{}:{:02}", behind / 3600, behind / 60 % 60);
                // Nothing but the platform reads the environment meanwhile, which waits for this.
                // unsafe(env)
                unsafe { std::env::set_var("TZ", zone) };
                record.wake();
            }
            Step::Open => {
                let Ok(Claim::Running(running)) = instance::claim(&self.dir) else {
                    panic!("a second start finds the first running");
                };
                let with = [OpenedWith::Link(OPENED.to_owned())];
                running.hand_over(&with).expect("the first start answers");
            }
            // SAFETY: it sends a signal to this process, which the platform hears.
            // unsafe(ffi)
            Step::Stop => unsafe {
                libc::kill(libc::getpid(), libc::SIGTERM);
            },
            _ => return false,
        }
        true
    }

    /// The link that was opened last.
    fn opened(&self) -> String {
        let opened = self.dir.join("xdg-open.opened");
        let (sender, url) = mpsc::channel();
        // Reading waits for the program to write, which it never does where no link opens.
        std::thread::spawn(move || sender.send(std::fs::read_to_string(opened)));
        match url.recv_timeout(PATIENCE) {
            Ok(url) => url.expect("the program writes which"),
            Err(_) => "nothing".to_owned(),
        }
    }
}

impl Drop for System {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
