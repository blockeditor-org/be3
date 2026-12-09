//! be-host's root path run in process for a test (plans/a_deterministic_test_host.md, step 11):
//! `be_host::testing`'s `RootShell` stepped on the test's thread, its instances in be-sim's
//! rounds and its server in memory (be-sim-host's `Seams`), which drive's commands reach
//! without a socket. What a test does to it is the same every run.

use std::time::Duration;

use beui_layer_drive::Reply;

/// How many frames a command may run in process per second a test would give it over drive's
/// socket: a frame runs only once what it waits on in process is done, so a wait that runs out
/// of them waits on what never comes.
const FRAMES_PER_SECOND: u64 = 120;

/// The window's size in points, as `SIZE` gives a host in a process of its own.
const WINDOW: (f32, f32) = (1100.0, 720.0);

/// The screen's size in points, as drive gives a headless host (be-tool-drive's `SCREEN`).
const SCREEN: (f32, f32) = (1440.0, 900.0);

/// The staged app be-host runs as its root by default.
const ROOT: &str = "be3.root";

/// A be-host in process with what it runs on.
pub(crate) struct InProcess {
    // The host goes first, then its seams.
    host: Option<be_host::testing::InProcess>,
    seams: be_sim_host::Seams,
    /// The dev workspace it opens.
    workspace: be_wasm_root_api::DevWorkspace,
    /// How many frames a command may run before it is given up (`set_timeout`).
    frames: usize,
}

impl InProcess {
    /// Starts be-host's root path with the dev workspace open, as `--dev-workspace` with no
    /// server's address does, on seams of its own.
    pub(crate) fn start() -> Result<Self, String> {
        let seams = be_sim_host::Seams::new(&be_sim_host::Setup::default())?;
        // As `--dev-workspace` with no server's address: the stack's own dev workspace, on no
        // test server.
        let workspace = be_wasm_root_api::DevWorkspace {
            server: None,
            token: None,
        };
        let mut started = Self {
            host: None,
            seams,
            workspace,
            frames: frames(be_tool_drive::TIMEOUT),
        };
        started.open()?;
        Ok(started)
    }

    /// Opens be-host on the seams, in their directory, which a restart opens again.
    fn open(&mut self) -> Result<(), String> {
        let host = be_host::testing::root(be_host::testing::Seams {
            app: ROOT.to_owned(),
            data_dir: self.data_dir(),
            net: self.seams.net().clone(),
            pacer: self.seams.pacer(),
            advance: Box::new(self.seams.advance()),
            wall: be_sim_host::WALL,
            window: beui::vec2(WINDOW.0, WINDOW.1),
            screen: Some(beui::vec2(SCREEN.0, SCREEN.1)),
            dev_workspace: Some(self.workspace.clone()),
        })?;
        self.host = Some(host);
        Ok(())
    }

    pub(crate) fn data_dir(&self) -> std::path::PathBuf {
        self.seams.directory().join("host")
    }

    pub(crate) fn set_timeout(&mut self, timeout: Duration) {
        self.frames = frames(timeout);
    }

    pub(crate) fn request(&mut self, words: &[&str]) -> Result<Reply, String> {
        let frames = self.frames;
        self.request_frames(words, frames)
    }

    pub(crate) fn request_within(
        &mut self,
        words: &[&str],
        timeout: Duration,
    ) -> Result<Reply, String> {
        self.request_frames(words, frames(timeout))
    }

    fn request_frames(&mut self, words: &[&str], frames: usize) -> Result<Reply, String> {
        let host = self.host.as_mut().ok_or("the host is not running")?;
        host.request(words, frames)
    }

    /// Closes it and opens it again on the same data, as a person quitting it and opening it
    /// again.
    pub(crate) fn restart(&mut self) -> Result<(), String> {
        self.close_host()?;
        self.open()
    }

    fn close_host(&mut self) -> Result<(), String> {
        let frames = self.frames;
        let host = self.host.as_mut().ok_or("the host is not running")?;
        host.close(frames)?;
        self.host = None;
        Ok(())
    }

    /// Asks it to close, and fails unless it does.
    pub(crate) fn close(mut self) -> Result<(), String> {
        self.close_host()
    }

    /// Waits for it to exit on its own, as it does once its root stopped.
    pub(crate) fn exits(mut self) -> Result<String, String> {
        let frames = self.frames;
        let host = self.host.as_mut().ok_or("the host is not running")?;
        host.exits(frames)?;
        Ok(String::new())
    }

    /// What it logged that a failed test reports: in process its log is the test's own output.
    pub(crate) fn log_report(&self) -> String {
        String::new()
    }
}

fn frames(timeout: Duration) -> usize {
    usize::try_from(timeout.as_secs().max(1) * FRAMES_PER_SECOND).unwrap_or(usize::MAX)
}
