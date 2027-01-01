use std::io::Read as _;
use std::os::fd::{FromRawFd as _, OwnedFd};
use std::process::{Command, Stdio};

use super::*;

const CHILD: &str = "BE_TEST_TERMINAL_CLOSED";

/// What it says as it stops goes to a terminal that takes nothing any more: it hears that it is
/// stopped all the same, and ends itself.
#[test]
fn a_process_whose_terminal_closed_still_stops() {
    if std::env::var_os(CHILD).is_some() {
        assert!(writeln!(io::stderr(), "gone").is_err(), "nobody reads it");
        let _stopping = Stopping::listen(Waker::new(|| println!("heard")));
        end(129, Duration::ZERO);
    }
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: it writes two descriptors, which are this function's own, and is given no name,
    // settings or size.
    // unsafe(ffi)
    let (master, slave) = unsafe {
        let made = libc::openpty(
            &raw mut master,
            &raw mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        assert_eq!(made, 0, "{}", io::Error::last_os_error());
        (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave))
    };
    drop(master);
    let name = std::thread::current().name().expect("a test's").to_owned();
    let mut child = Command::new(std::env::current_exe().expect("the tests' program"))
        .args([&name, "--exact", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::from(slave))
        .spawn()
        .expect("it starts");
    let mut said = String::new();
    let mut out = child.stdout.take().expect("its output");
    out.read_to_string(&mut said).expect("what it says");
    let ended = child.wait().expect("it ends");
    assert_eq!(ended.code(), Some(129), "{said}");
    assert!(said.contains("heard"), "{said}");
}
