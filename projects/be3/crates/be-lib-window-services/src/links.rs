//! Opening a link in the person's browser on a desktop.

use std::process::{Command, Stdio};

use be_lib_window_system::links::Unopened;

/// Opens `url` with the program the desktop opens links with.
pub fn open(url: &str) -> Result<(), Unopened> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut command = Command::new("xdg-open");
    let mut child = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| Unopened::Failed(format!("Could not open a browser: {error}.")))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
