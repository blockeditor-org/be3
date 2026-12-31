use std::cell::Cell;
use std::time::{Duration, Instant};

use be_tool_drive::Driven;
use beui_layer_drive::Reply;
use beui_paint_format::Painting;
use beui_paint_snapshot::Snapshot;

mod in_process;
mod player;
mod secrets;

pub use be_host_server::testing::{Account, Server};
pub use player::Player;
pub use secrets::Secret;

/// A test's own server, in memory in the world its devices run in (`in_process`), on the
/// test's clock: its devices' clocks start at the test's moment, so the server's does too, since
/// it stamps when it took each edit, which a device reads against when the edit was made.
pub fn server() -> Server {
    in_process::World::server()
}

/// How long `wait_still` moves the clock on between two looks, and how many it takes.
const STILL_STEP: u32 = 100;
const STILL_STEPS: usize = 50;
const SIZE: &str = "1100x720";
/// The PineNote's panel, held upright.
const EPAPER_SIZE: &str = "936x1248@1.5";
/// How long the clock goes on after a gesture an e-paper panel is judged by, and before it: past
/// the wait before a loading bar shows.
const PANEL_SETTLES: u32 = 400;
const MISSING_EDITOR: [&str; 2] = ["Unsupported block type", "No block types match."];
const SLOW_WAIT: Duration = Duration::from_secs(5);
/// How long a failed test's report waits for the host to say what it is out of step with.
const OUT_OF_STEP_WAIT: Duration = Duration::from_secs(5);
const FILES: &str = "Pane \"Files\"";
const DESKTOP: &str = "Pane \"Desktop\"";
const SHOW_A_CODE: &str = "Button \"Show a code\"";
const FILE_TREE: &str = "#file-tree.search";
/// What a host running a root shows once it runs: the drawing of what the root shows
/// (projects/be3/crates/be-host/src/root.rs).
const ROOT_SHOWN: &str = "#root";

/// be-host started headless with the dev workspace open, driven as `drive` drives it, for a test
/// of what happens between editors (projects/be3/guides/testing_a_gui.md, 6). It runs be-root, as be-host
/// does by default.
///
/// The clock is stopped as the host starts, so time passes only with [`HostTest::pause`], which
/// costs only the frames it runs; a closing menu or sheet stays until a pause as long as its
/// animation. The wall clock is the headless platform's fixed moment plus the frame clock.
/// A test that does not end with [`HostTest::close`] fails.
///
/// Each host embeds a server of its own, except a device ([`HostTest::device`]), which joins a
/// [`Server`] the test owns as a device of one of its accounts: a test of what happens between
/// devices (sync, going offline, restarting) runs two of them.
pub struct HostTest {
    host: Option<Host>,
    steps: Vec<String>,
    recorded: Option<Snapshot>,
    /// Where its last start was recorded (`start_recorded_on_a_phone`).
    start: std::path::PathBuf,
    overflows: Vec<String>,
    crop: Option<String>,
    /// The window `snapshot` paints, as `windows` numbers it, where not the main one.
    window: Option<String>,
    started: Instant,
    reported: Cell<bool>,
    /// Whether it runs the desktop (`--desktop`).
    desktop: bool,
    editors: Option<String>,
    /// Whether apps may stop in it (`expect_stops`).
    expects_stops: bool,
    /// Whether its window is a phone's, which `click` taps.
    phone: bool,
    device: Option<Device>,
    /// The programs it started in the desktop's compositor (`open_test_window`), stopped as it
    /// ends.
    programs: Vec<std::process::Child>,
}

/// How [`HostTest::start`] starts the host. The default is be-root (be-host's default) on the
/// dev workspace, painted without a GPU (`BEUI_RENDERER=none`): the root and its apps are given
/// no device, so they draw nothing and only paint, which is all a snapshot compares. Ask for
/// [`Options::gpu`] where a test needs what is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// The desktop (`--desktop`) rather than the Files pane.
    pub desktop: bool,
    /// A GPU renderer (lavapipe), whose device the root and its apps draw on: for a test that
    /// reads the window's pixels ([`HostTest::shot`]) or what a texture holds (a kept thumbnail,
    /// a program window's picture), or loses the device. A preview's texture paints without it,
    /// as the same shape. It costs a test about a tenth more CPU.
    pub gpu: bool,
    /// The displays it shows windows on, as `BEUI_HEADLESS_DISPLAYS` takes them
    /// (projects/be3/guides/running/drive.md), in place of its one window: with
    /// [`Options::desktop`], which shows each display's view.
    pub displays: Option<&'static str>,
    /// An e-paper tablet of the PineNote's size with no keyboard, as `BEUI_HEADLESS_EPAPER` makes
    /// it (projects/be3/guides/running/drive.md): with [`Options::desktop`], as the PineNote runs,
    /// and without it the session it shows, in process.
    pub epaper: bool,
    /// The seed its rounds hold calls back by, in place of the canonical schedule or the one
    /// `stress --seeds` names (projects/be3/guides/test_host.md, Seeds): for a thorough test that
    /// goes through many. In process only.
    pub seed: Option<u64>,
    /// The root that shows the root's windows in the host's, as be-space does under
    /// `BEUI_LAYERS=space`, by its module; not with [`Options::desktop`].
    pub space: Option<&'static str>,
    /// Hears which frames its guests are given and send say they are secret
    /// ([`HostTest::secrets`]), in place of recording them. In process only.
    pub secrets: bool,
    /// Records for bug reports, as one whose person turned that on before it started: with the
    /// strip over its root ([`HostTest::recordings`]). In process only.
    pub reports: bool,
    /// Has its recordings go on from copies of its guests' memories all the time, as those of a
    /// long run do, with [`Options::reports`].
    pub copies: bool,
}

/// What a host joined to a test's [`Server`] keeps: its account. Its own network to the
/// server is its host's (`in_process::InProcess::link`).
struct Device {
    account: Account,
    /// Whether it is drawn, as [`Options::gpu`] says.
    gpu: bool,
}

/// The be-host a test drives: in process (`in_process`), or, as the desktop, in a process of its
/// own over drive's socket, which a test reaches the same way.
enum Host {
    Process(Driven),
    InProcess(in_process::InProcess),
}

impl Host {
    fn request(&self, words: &[&str]) -> Result<Reply, String> {
        match self {
            Self::Process(driven) => driven.request(words),
            Self::InProcess(host) => host.request(words),
        }
    }

    fn request_within(&self, words: &[&str], timeout: Duration) -> Result<Reply, String> {
        match self {
            Self::Process(driven) => driven.request_within(words, timeout),
            Self::InProcess(host) => host.request_within(words, timeout),
        }
    }

    fn set_timeout(&mut self, timeout: Duration) {
        match self {
            Self::Process(driven) => driven.set_timeout(timeout),
            Self::InProcess(host) => host.set_timeout(timeout),
        }
    }

    fn press_memory(&mut self, pressed: bool) -> Result<(), String> {
        match self {
            Self::Process(_) => {
                Err("a host in a process of its own reads its system's memory".to_owned())
            }
            Self::InProcess(host) => host.press_memory(pressed),
        }
    }

    fn start_screen_lock(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a desktop has a screen lock already".to_owned()),
            Self::InProcess(host) => host.start_screen_lock(),
        }
    }

    fn lock(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a host in a process of its own locks on super+l".to_owned()),
            Self::InProcess(host) => host.lock(),
        }
    }

    fn stop(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => {
                Err("a desktop may share its process, so no signal stops it alone".to_owned())
            }
            Self::InProcess(host) => host.stop(),
        }
    }

    fn type_and_close(&mut self, text: &str) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("nothing says when its next frame is".to_owned()),
            Self::InProcess(host) => host.type_and_close(text),
        }
    }

    fn type_leave_and_end(&mut self, text: &str) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a desktop is never ended in the background".to_owned()),
            Self::InProcess(host) => host.type_leave_and_end(text),
        }
    }

    fn end_and_start(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a desktop is never ended with no word".to_owned()),
            Self::InProcess(host) => host.end_and_start(),
        }
    }

    fn start_again(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a desktop starts again by `restart` alone".to_owned()),
            Self::InProcess(host) => host.start_again(),
        }
    }

    fn panic_and_start(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a host in a process of its own ends with it".to_owned()),
            Self::InProcess(host) => host.panic_and_start(),
        }
    }

    fn give_share_sheet(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => {
                Err("a host in a process of its own has its platform's share sheet".to_owned())
            }
            Self::InProcess(host) => host.give_share_sheet(),
        }
    }

    fn put_on_phone(&mut self, held: in_process::Held) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a host in a process of its own has its own window".to_owned()),
            Self::InProcess(host) => host.put_on_phone(held),
        }
    }

    fn be_touched(&mut self) -> Result<(), String> {
        match self {
            Self::Process(_) => Err("a host in a process of its own has its own window".to_owned()),
            Self::InProcess(host) => host.be_touched(),
        }
    }

    fn restart(&mut self) -> Result<(), String> {
        match self {
            Self::Process(driven) => driven.restart().map_err(|error| error.to_string()),
            Self::InProcess(host) => host.restart(),
        }
    }

    fn close(self) -> Result<(), String> {
        match self {
            Self::Process(driven) => driven.close(),
            Self::InProcess(host) => host.close(),
        }
    }

    fn exits(self) -> Result<String, String> {
        match self {
            Self::Process(driven) => driven.exits(),
            Self::InProcess(host) => host.exits(),
        }
    }

    /// Its own network to the test's server, for a device in process.
    fn link(&self) -> Option<&be_host_server::testing::Link> {
        match self {
            Self::Process(_) => None,
            Self::InProcess(host) => host.link(),
        }
    }

    fn log_report(&self) -> String {
        match self {
            Self::Process(driven) => driven.log_report(),
            Self::InProcess(host) => host.log_report(),
        }
    }
}

impl HostTest {
    /// Starts the host with the dev workspace open, as `options` says.
    pub fn start(options: Options) -> Self {
        match options.desktop {
            true => Self::desktop(options, DESKTOP),
            false => Self::in_process(&options),
        }
    }

    /// Answers for the hosts an app reaches besides the server (`be_sim_host::Web::serve`).
    pub fn serve_web(&self, serve: impl Fn(&str) -> be_sim_host::Answer + Send + Sync + 'static) {
        match &self.host {
            Some(Host::InProcess(host)) => host.web().serve(serve),
            _ => panic!("only a host in process reaches a test's web"),
        }
    }

    /// Starts the host with no workspace, on no account: be-root shows its onboarding. It runs
    /// in process, as [`HostTest::start`] does by default.
    pub fn signed_out() -> Self {
        Self::root(be_host_root::BE_ROOT, Options::default())
    }

    /// Starts the host with the module `app`, among those staged, as the root guest in place of
    /// be-root, with no workspace, in process.
    pub fn root(app: &str, options: Options) -> Self {
        assert!(!options.desktop, "the desktop runs under be-root alone");
        let started = Instant::now();
        let host = in_process::InProcess::root(app, &options)
            .unwrap_or_else(|error| panic!("be-host did not start in process: {error}"));
        Self::with_host(Host::InProcess(host), started, ROOT_SHOWN, false, None)
    }

    /// Starts a device of `account` on its test [`Server`], in a data directory of its own,
    /// under the root, painted without a GPU as [`Options`]' default is, and opens its My files as `start` does: the account's first device,
    /// which sets its key. Start its other devices with [`HostTest::another_device`], which
    /// unlocks them with that key.
    pub fn device(account: &Account) -> Self {
        Self::join(account, FILES, &Options::default())
    }

    /// Starts a device of `account` as [`HostTest::device`] does, which records as
    /// [`Options::reports`] says.
    pub fn recorded_device(account: &Account) -> Self {
        let options = Options {
            reports: true,
            ..Options::default()
        };
        Self::join(account, FILES, &options)
    }

    /// Starts a device of `account` as [`HostTest::device`] does, drawn as [`Options::gpu`] says.
    pub fn drawn_device(account: &Account) -> Self {
        let options = Options {
            gpu: true,
            ..Options::default()
        };
        Self::join(account, FILES, &options)
    }

    /// Starts a device of `account` as [`HostTest::device`] does, returning once it shows
    /// `ready` rather than its My files: for a test of what it shows on its way there, such as
    /// a fault of the server's ([`Server::refuse`]) stopping it.
    pub fn device_until(account: &Account, ready: &str) -> Self {
        Self::join(account, ready, &Options::default())
    }

    /// Starts another device of this one's account, as [`HostTest::device`] does, and pairs it
    /// with this one, as a person adding a device does: the new device shows a code, which is
    /// typed into this one. It is drawn if this one is, and returns once it shows its My files.
    pub fn another_device(&mut self) -> Self {
        let (mut other, code) = self.unpaired_device();
        self.wait("Add a device");
        self.click("TextInput \"Code\"");
        self.type_text(&code);
        self.click("Button \"Approve\"");
        self.gone("Add a device");
        other.wait(FILE_TREE);
        other
    }

    /// Starts another device of this one's account, as [`HostTest::another_device`] does, up to
    /// the code it shows to pair: the device and its code. This one asks whether to add it
    /// (`Add a device`) as the new one asks, which a test answers, or holds unanswered while
    /// this one is busy.
    pub fn unpaired_device(&mut self) -> (Self, String) {
        let Device { account, gpu } = self.joined("unpaired_device");
        let options = Options {
            gpu: *gpu,
            ..Options::default()
        };
        let mut other = Self::join(account, SHOW_A_CODE, &options);
        other.click(SHOW_A_CODE);
        other.wait("#unlock.code");
        let tree = other.tree();
        let code = tree
            .split('"')
            .find(|word| pairing_code(word))
            .unwrap_or_else(|| other.fail("the new device shows no pairing code"))
            .to_owned();
        (other, code)
    }

    /// Closes the host, failing unless it exits cleanly, and starts it again on the data it
    /// kept, as a person quitting it and opening it again. A device keeps its network: one
    /// [`HostTest::offline`] starts offline.
    pub fn restart(&mut self) {
        self.restart_to(match self.desktop {
            true => DESKTOP,
            false => FILES,
        });
    }

    /// Has the host's window be a phone's of `size` (`WIDTHxHEIGHT`) from now on, pointed at by
    /// finger with no mouse: a host run in process only. A window that is only narrow is `resize`d.
    pub fn become_a_phone(&mut self, size: &str) {
        self.steps.push("# pointed at by finger".to_owned());
        let touched = self
            .host
            .as_mut()
            .expect("the host is still open")
            .be_touched();
        if let Err(error) = touched {
            self.fail(&format!("the host is not pointed at by finger: {error}"));
        }
        self.phone = true;
        self.run(&["resize", size]);
    }

    /// Closes the host and starts it again as [`HostTest::restart`] does, its window now a phone's,
    /// which shows `shown`: a host run in process only.
    pub fn restart_on_a_phone(&mut self, shown: &str) {
        self.steps.push("# on a phone".to_owned());
        self.restart_held(in_process::Held::Upright, shown);
    }

    /// As [`HostTest::restart_on_a_phone`] does, the phone on its side with its camera's cutout at
    /// the left.
    pub fn restart_on_a_phone_on_its_side(&mut self, shown: &str) {
        self.steps.push("# on a phone on its side".to_owned());
        self.restart_held(in_process::Held::OnItsSide, shown);
    }

    fn restart_held(&mut self, held: in_process::Held, shown: &str) {
        let put = self
            .host
            .as_mut()
            .expect("the host is still open")
            .put_on_phone(held);
        if let Err(error) = put {
            self.fail(&format!("the host was not put on a phone: {error}"));
        }
        self.phone = true;
        self.restart_to(shown);
    }

    /// Closes the host and starts it again as [`HostTest::restart`] does, over what it kept once
    /// `sql` changed it in its database `file` (`accounts.sqlite3`, `be-refs.sqlite3`), as another
    /// build of the app or a fault may have left it, which then shows `shown`: a host run in
    /// process only.
    pub fn restart_over(&mut self, file: &str, sql: &str, shown: &str) {
        self.steps.push(format!("# over {file}: {sql}"));
        let database = self.data_dir().join("granted").join("stack").join(file);
        let sql = sql.to_owned();
        let changed = match self.driven() {
            Host::InProcess(host) => host.before_next_start(Box::new(move || {
                be_lib_sqlite_schema::open(&database)
                    .and_then(|database| database.execute_batch(&sql))
                    .map_err(|error| format!("{}: {error}", database.display()))
            })),
            Host::Process(_) => Err("only a host in process is changed as it restarts".to_owned()),
        };
        if let Err(why) = changed {
            self.fail(&why);
        }
        self.restart_to(shown);
    }

    /// Closes the host and starts it again as [`HostTest::restart_on_a_phone`] does, with what its
    /// apps present a frame late, and a guest that hangs as it first calls a method (`hung`, as
    /// [`HostTest::hang`]). [`HostTest::start_shown`] says what its window showed since.
    pub fn start_recorded_on_a_phone(&mut self, hung: Option<(&str, &str)>) {
        let into = std::env::temp_dir().join(format!("start-{}", uuid::Uuid::new_v4()));
        self.start.clone_from(&into);
        let hung = hung.map(|(guest, method)| (guest.to_owned(), method.to_owned()));
        self.run(&["settle"]);
        self.steps.push("# a start on a phone, recorded".to_owned());
        let host = self.host.as_mut().expect("the host is still open");
        let started = match host {
            Host::Process(_) => Err("a host in a process of its own is not recorded".to_owned()),
            Host::InProcess(host) => (host.put_on_phone(in_process::Held::Upright))
                .and_then(|()| host.record_start(into, hung))
                .and_then(|()| host.restart()),
        };
        if let Err(error) = started {
            self.fail(&format!("the host did not start on a phone: {error}"));
        }
        self.phone = true;
    }

    /// Each different picture the window showed since its recorded start, in order, in grey.
    pub fn start_shown(&self) -> Vec<Vec<u8>> {
        let mut kept: Vec<_> = std::fs::read_dir(&self.start)
            .expect("the recording is kept")
            .map(|entry| entry.expect("a kept frame").path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "pgm"))
            .collect();
        kept.sort();
        kept.iter()
            .map(|path| {
                let picture = std::fs::read(path).expect("a kept frame is read");
                // After three lines that say what it is.
                let mut lines = picture
                    .iter()
                    .enumerate()
                    .filter(|(_, byte)| **byte == b'\n');
                let (header, _) = lines.nth(2).expect("a PGM has a header");
                picture[header + 1..].to_vec()
            })
            .collect()
    }

    /// How many of them it showed after its background alone.
    pub fn start_seen(&self) -> usize {
        let blank = |picture: &&Vec<u8>| picture.iter().all(|grey| *grey == picture[0]);
        self.start_shown().iter().skip_while(blank).count()
    }

    fn restart_to(&mut self, shown: &str) {
        self.run(&["settle"]);
        self.check_stopped();
        self.steps.push("restart".to_owned());
        let restarted = self
            .host
            .as_mut()
            .expect("the host is still open")
            .restart();
        if let Err(error) = restarted {
            self.fail(&format!("the host did not restart: {error}"));
        }
        self.wait(shown);
        self.run(&["clock", "stop"]);
    }

    /// Has the host take its system to be short of memory, or not, whatever it is, as be-host's
    /// memory sampler would say: a host run in process only, since one in a process of its own
    /// reads its system's.
    pub fn press_memory(&mut self, pressed: bool) {
        self.steps.push(format!("# memory pressed: {pressed}"));
        let pressed = self
            .host
            .as_mut()
            .expect("the host is still open")
            .press_memory(pressed);
        if let Err(error) = pressed {
            self.fail(&format!("the host's memory could not be pressed: {error}"));
        }
    }

    /// Gives the session a screen lock, as a login session's has, so its root locks it on
    /// Super+L: a host run in process only.
    pub fn start_screen_lock(&mut self) {
        self.steps.push("# with a screen lock".to_owned());
        let started = self
            .host
            .as_mut()
            .expect("the host is still open")
            .start_screen_lock();
        if let Err(error) = started {
            self.fail(&format!("the host has no screen lock: {error}"));
        }
    }

    /// Locks the session, as logind does, before the host's next frame: a host run in process
    /// only.
    pub fn lock(&mut self) {
        self.steps.push("# locked".to_owned());
        let locked = self.host.as_mut().expect("the host is still open").lock();
        if let Err(error) = locked {
            self.fail(&format!("the host was not locked: {error}"));
        }
    }

    /// Has the system stop the host from its next frame on, as a shutdown does, whatever is still
    /// unsaved: a host run in process only. [`HostTest::start_again`] or [`HostTest::stops_after`]
    /// waits for its exit.
    pub fn stop(&mut self) {
        self.steps.push("# the system stops it".to_owned());
        let stopped = self.host.as_mut().expect("the host is still open").stop();
        if let Err(error) = stopped {
            self.fail(&format!("the host was not stopped: {error}"));
        }
    }

    /// Types `text` and asks the window to close before the host's next frame, which hands the
    /// root what was typed: a host run in process only.
    pub fn type_and_close(&mut self, text: &str) {
        self.steps
            .push("# typed into and closed at once".to_owned());
        let host = self.host.as_mut().expect("the host is still open");
        if let Err(error) = host.type_and_close(text) {
            self.fail(&error);
        }
    }

    /// Types `text`, if any, puts the host in the background with no frame after, and ends it
    /// there with no word, as a phone's system does. Then starts it again on the data it kept: a host run in
    /// process only.
    pub fn type_leave_and_end(&mut self, text: &str) {
        self.steps.push("# left and ended at once".to_owned());
        let host = self.host.as_mut().expect("the host is still open");
        if let Err(error) = host.type_leave_and_end(text) {
            self.fail(&error);
        }
        self.wait(FILES);
        self.run(&["clock", "stop"]);
    }

    /// Ends the host in front of the person with no word, as a fault does, and starts it again on
    /// the data it kept: a host run in process only.
    pub fn end_and_start(&mut self) {
        self.steps.push("# ended at once".to_owned());
        let host = self.host.as_mut().expect("the host is still open");
        if let Err(error) = host.end_and_start() {
            self.fail(&error);
        }
        self.wait(FILES);
        self.run(&["clock", "stop"]);
    }

    /// Has the host's next frame panic, which ends it, and starts it again on the data it kept: a
    /// host run in process only.
    pub fn panic_and_start(&mut self) {
        self.steps.push("# ended by a panic".to_owned());
        let host = self.host.as_mut().expect("the host is still open");
        if let Err(error) = host.panic_and_start() {
            self.fail(&error);
        }
        self.wait(FILES);
        self.run(&["clock", "stop"]);
    }

    /// Waits for the host to exit on its own, while its clock stands, and starts it again on the
    /// data it kept: a host run in process only.
    pub fn start_again(&mut self) {
        self.steps.push("# started again".to_owned());
        let host = self.host.as_mut().expect("the host is still open");
        if let Err(error) = host.start_again() {
            self.fail(&format!("the host did not start again: {error}"));
        }
        self.wait(FILES);
        self.run(&["clock", "stop"]);
    }

    /// Closes the host and starts it again as [`HostTest::restart`] does, its window now with a
    /// share sheet, as a phone's or a browser's has: a host run in process only.
    pub fn restart_with_share_sheet(&mut self) {
        self.steps.push("# with a share sheet".to_owned());
        let given = self
            .host
            .as_mut()
            .expect("the host is still open")
            .give_share_sheet();
        if let Err(error) = given {
            self.fail(&format!("the host was given no share sheet: {error}"));
        }
        self.restart();
    }

    /// Takes this device's network to the server away: its connections drop and it cannot
    /// connect, as a laptop that lost its Wi-Fi. It returns once the device knows
    /// (`drive offline`). What it does meanwhile waits in its outbox.
    pub fn offline(&mut self) {
        self.steps.push("# offline".to_owned());
        self.link("offline").offline(true);
        self.run(&["offline"]);
    }

    /// Takes this device's network away without a word, as a network that drops what it is sent
    /// and answers nothing: its connections stay open but carry nothing, and a new one is
    /// accepted and never answered. Unlike [`HostTest::offline`], the device is not told and does
    /// not know at once; it returns at once.
    pub fn unreachable(&mut self) {
        self.steps.push("# unreachable".to_owned());
        let link = self.link("unreachable");
        link.hold_new(true);
        link.stall();
    }

    /// Gives this device its network back and tells it so (`drive network`), as the system tells
    /// a program the network came back, so it reconnects at once instead of when its wait for
    /// the next try runs out. Wait for what it should catch up on with [`HostTest::synced`].
    pub fn online(&mut self) {
        self.steps.push("# online".to_owned());
        let link = self.link("online");
        // Connections held by `unreachable` never reached the server: end them, as a
        // network that comes back resets what timed out on it.
        link.hold_new(false);
        link.cut();
        link.offline(false);
        self.run(&["network"]);
    }

    /// Has a gateway in front of the server refuse whatever token this device brings from now on,
    /// ending its connections.
    pub fn refused_at_a_gateway(&mut self) {
        self.steps.push("# refused at a gateway".to_owned());
        let link = self.link("refused_at_a_gateway");
        link.refuse_at_a_gateway(true);
        link.cut();
        self.run(&["network"]);
    }

    /// Has the server be of another build than this device from now on, or, not `another`, of its
    /// own again, as one that is updated, ending the device's connections and telling it so
    /// (`drive network`).
    pub fn served_by_another_build(&mut self, another: bool) {
        self.steps
            .push(format!("# served by another build: {another}"));
        let link = self.link("served_by_another_build");
        link.serve_as_another_build(another);
        link.cut();
        self.run(&["network"]);
    }

    /// Waits until the device is connected to its server, has sent everything it kept, and has
    /// asked for what changed while it was away (`drive synced`). What another device changes
    /// arrives as the server pushes it, after that: wait for it to show.
    pub fn synced(&mut self) {
        self.run(&["synced"]);
    }

    fn joined(&self, what: &str) -> &Device {
        self.device.as_ref().unwrap_or_else(|| {
            self.fail(&format!(
                "{what} is for a device of a test's server; start it with HostTest::device"
            ))
        })
    }

    /// This device's own network to its test [`Server`].
    fn link(&self, what: &str) -> &be_host_server::testing::Link {
        self.joined(what);
        self.driven()
            .link()
            .unwrap_or_else(|| self.fail(&format!("{what} is for a device in process")))
    }

    /// Starts a device of `account` in process, in its server's world, as `options`
    /// say, and waits for `ready`.
    fn join(account: &Account, ready: &str, options: &Options) -> Self {
        let started = Instant::now();
        let host = in_process::InProcess::device(account, options)
            .unwrap_or_else(|error| panic!("be-host did not start in process: {error}"));
        let device = Device {
            account: account.clone(),
            gpu: options.gpu,
        };
        Self::with_host(Host::InProcess(host), started, ready, false, Some(device))
    }

    /// Starts be-host as the desktop with the dev workspace open and waits for `ready`: in a
    /// process of its own, since it is a Wayland compositor, which other programs connect to.
    fn desktop(options: Options, ready: &str) -> Self {
        let started = Instant::now();
        let host = Driven::start(be_tool_drive::Start {
            program: std::env::var("BE_HOST")
                .expect("BE_HOST names the host to test; run these through ./scripts/buck test //projects/be3/crates/be-host-tests:test"),
            arguments: vec!["--dev-workspace".to_owned(), "--desktop".to_owned()],
            size: match options.epaper {
                true => EPAPER_SIZE,
                false => SIZE,
            }
            .to_owned(),
            libraries: std::env::var("HOST_LIBRARIES").ok(),
            render: options.gpu,
            environment: [
                ("BEUI_HEADLESS_DISPLAYS", options.displays),
                ("BEUI_HEADLESS_EPAPER", options.epaper.then_some("1")),
            ]
            .into_iter()
            .filter_map(|(name, value)| Some((name.to_owned(), value?.to_owned())))
            .collect(),
            ..be_tool_drive::Start::default()
        })
        .unwrap_or_else(|error| panic!("be-host did not start: {error}{}", log_named(&error)));
        Self::with_host(Host::Process(host), started, ready, true, None)
    }

    /// Starts be-host's root path in process with the dev workspace open, in place of a process
    /// of its own (`in_process`).
    fn in_process(options: &Options) -> Self {
        let started = Instant::now();
        let host = in_process::InProcess::start(options)
            .unwrap_or_else(|error| panic!("be-host did not start in process: {error}"));
        Self::with_host(Host::InProcess(host), started, FILES, false, None)
    }

    fn with_host(
        host: Host,
        started: Instant,
        ready: &str,
        desktop: bool,
        device: Option<Device>,
    ) -> Self {
        let mut test = Self {
            host: Some(host),
            steps: Vec::new(),
            start: std::path::PathBuf::default(),
            recorded: None,
            overflows: Vec::new(),
            crop: None,
            window: None,
            started,
            reported: Cell::new(false),
            desktop,
            programs: Vec::new(),
            editors: std::env::var("HOST_TEST_APPS").ok(),
            expects_stops: false,
            phone: false,
            device,
        };
        test.wait(ready);
        test.run(&["clock", "stop"]);
        test
    }

    pub fn run(&mut self, words: &[&str]) -> String {
        let answered = self.asked(words);
        self.answered(words, answered)
    }

    /// Asks the host `words`, a row of the files that the sidebar and a page each list once being
    /// the sidebar's (`row_of_the_sidebar`).
    fn asked(&self, words: &[&str]) -> Result<Reply, String> {
        let answered = self.driven().request(words);
        let (Err(error) | Ok(Reply::Error(error))) = &answered else {
            return answered;
        };
        let twice = error.contains("lines of the tree contain \"TreeItem ")
            || error.starts_with("the test id file-tree.") && error.contains("nodes on screen");
        let tree = match self.driven().request(&["tree"]) {
            Ok(Reply::Text(tree)) if twice => tree,
            _ => return answered,
        };
        let rows: Vec<String> = (words.iter())
            .map(
                |word| match word.starts_with("TreeItem ") || word.starts_with("#file-tree.") {
                    true => row_of_the_sidebar(&tree, word).unwrap_or_else(|| (*word).to_owned()),
                    false => (*word).to_owned(),
                },
            )
            .collect();
        self.driven()
            .request(&rows.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn answered(&mut self, words: &[&str], answered: Result<Reply, String>) -> String {
        self.steps.push(line(words));
        match answered {
            Ok(Reply::Text(text)) => text,
            Ok(Reply::Error(error)) => self.fail(&error),
            Ok(_) => self.fail(&format!(
                "{} answered with something other than text",
                words[0]
            )),
            Err(error) => self.fail(&error),
        }
    }

    pub fn wait(&mut self, target: &str) {
        if self.within(SLOW_WAIT, &["wait", target]).is_ok() {
            self.steps.push(line(&["wait", target]));
            return;
        }
        self.check_editors();
        self.check_stopped();
        self.run(&["wait", target]);
    }

    /// Fails at once, naming the app, when one has stopped (it panicked, trapped or stopped
    /// responding, projects/be3/guides/apps/runtime.md, When an app stops), unless the test
    /// expects it ([`HostTest::expect_stops`]): in a slow wait, rather than when it runs out, and as
    /// the host closes or restarts, since the root opens again what stopped and a test would pass.
    fn check_stopped(&mut self) {
        if self.expects_stops {
            return;
        }
        let Ok(Reply::Text(running)) = self.driven().request(&["running"]) else {
            return;
        };
        let Some(stopped) = running.lines().find(|line| line.contains(" stopped: ")) else {
            return;
        };
        self.fail(&format!(
            "an app stopped: {stopped}. \"The app stopped responding\" is a step that ran past STEP_TIMEOUT, which a crowded build server can cause."
        ));
    }

    fn within(&mut self, timeout: Duration, words: &[&str]) -> Result<Reply, String> {
        let host = self.host.as_mut().expect("the host is still open");
        host.set_timeout(timeout);
        let reply = host.request(words);
        host.set_timeout(be_tool_drive::TIMEOUT);
        reply
    }

    fn check_editors(&mut self) {
        let tree = self.tree();
        let Some(shown) = MISSING_EDITOR.iter().find(|text| tree.contains(*text)) else {
            return;
        };
        let value = |marker: &str, prefix: &str, end: char| {
            tree.lines()
                .skip_while(|line| !line.contains(marker))
                .find_map(|line| line.split_once(prefix))
                .map(|(_, rest)| rest.split(end).next().unwrap_or_default().to_owned())
        };
        let needle = match *shown == MISSING_EDITOR[0] {
            true => value("Type: ", "Type: ", '"'),
            false => value("#picker.search", "value=\"", '"')
                .map(|search| format!("\"display_name\": \"{search}\"")),
        };
        let editors = match &self.editors {
            Some(editors) => format!(
                "its host stages only the apps {editors}: add {} to this test's apps in projects/be3/crates/be-host-tests/BUCK",
                needle
                    .as_deref()
                    .map_or_else(Vec::new, editors_naming)
                    .join(" or ")
            ),
            None => "its host stages every editor, and none edits this block's type".to_owned(),
        };
        self.fail(&format!(
            "the host shows {shown:?}: this test opens or creates a block of a type no staged editor edits; {editors}"
        ));
    }

    /// Waits for `target` to go, as [`HostTest::wait`] waits for one to come: it first says
    /// why when an app stopped, rather than when the wait runs out.
    pub fn gone(&mut self, target: &str) {
        if self.within(SLOW_WAIT, &["wait", "not", target]).is_ok() {
            self.steps.push(line(&["wait", "not", target]));
            return;
        }
        self.check_stopped();
        self.run(&["wait", "not", target]);
    }

    /// Clicks at once when the target is on screen, and otherwise waits for it first. On a phone it
    /// is a finger's tap. A gesture
    /// that needs a point takes it from [`HostTest::place`] and sends it with [`HostTest::run`].
    pub fn click(&mut self, target: &str) -> String {
        let verb = match self.phone {
            true => "tap",
            false => "click",
        };
        self.when_shown(target, &[verb, target])
    }

    pub fn double_click(&mut self, target: &str) -> String {
        self.when_shown(target, &["click", target, "double"])
    }

    fn when_shown(&mut self, target: &str, words: &[&str]) -> String {
        match self.asked(words) {
            Err(error) if missing(&error) => {
                self.wait(target);
                self.run(words)
            }
            answered => self.answered(words, answered),
        }
    }

    pub fn type_text(&mut self, text: &str) -> String {
        self.run(&["type", text])
    }

    /// Does `gesture` with the clock stopped and `step on` while recording each frame, and fails
    /// when an e-paper panel drawing them would flash, show a state that should not exist, or ink
    /// a pen late (`drive epaper`, be-tool-drive's `epaper`). It prints the report, which names
    /// each frame and area, and leaves the recording with a picture of each problem beside it,
    /// which `stress` keeps. It needs [`Options::gpu`].
    pub fn settles_at_once<R>(&mut self, gesture: &str, does: impl FnOnce(&mut Self) -> R) {
        let dir = std::env::var_os(be_tool_drive::KEEP_LOGS)
            .map_or_else(std::env::temp_dir, std::path::PathBuf::from)
            .join(format!(
                "panel-{}-{}",
                std::process::id(),
                gesture.replace(|letter: char| !letter.is_alphanumeric(), "-")
            ));
        self.run(&["step", "on"]);
        self.pause(PANEL_SETTLES);
        self.run(&["record", "start", &dir.to_string_lossy()]);
        // The frame the gesture is compared with.
        self.run(&["state"]);
        does(self);
        self.pause(PANEL_SETTLES);
        self.run(&["record", "stop"]);
        self.run(&["step", "off"]);
        let mut judged = be_tool_drive::epaper::report(&dir, false);
        if matches!(&judged, Ok(report) if report.problems > 0) {
            judged = be_tool_drive::epaper::report(&dir, true);
        }
        let report = judged.unwrap_or_else(|error| self.fail(&format!("{gesture}: {error}")));
        if report.changes == 0 {
            self.fail(&format!("{gesture} changes nothing the window shows"));
        }
        if report.problems > 0 {
            self.fail(&format!(
                "an e-paper panel shows {gesture} with {} problem(s), each drawn before, in and after its frame in {}/problem-N.png (`stress` keeps them under target/stress):\n{}",
                report.problems,
                dir.display(),
                report.text
            ));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// How many bytes each guest of a host in process sent so far, by its name and the method
    /// of the call each frame started or answered (`be_sim::Rounds::sent`): what crosses from
    /// the apps, the type modules and the block stack to the host as the test does something.
    pub fn sent(&self) -> std::collections::BTreeMap<(String, Option<be_wasm_ops::MethodId>), u64> {
        match self.driven() {
            Host::InProcess(host) => host.sent(),
            Host::Process(_) => self.fail("only a host in process counts what its guests send"),
        }
    }

    /// Each guest a host in process loaded since it started that is recorded, and its recording so
    /// far, in the order they were loaded ([`Options::reports`]).
    pub fn recordings(&self) -> Vec<(String, Vec<u8>)> {
        match self.driven() {
            Host::InProcess(host) => host.recordings(),
            Host::Process(_) => self.fail("only a host in process keeps its recordings"),
        }
    }

    /// Where a host in process keeps everything.
    pub fn data_dir(&self) -> std::path::PathBuf {
        match self.driven() {
            Host::InProcess(host) => host.data_dir(),
            Host::Process(_) => self.fail("only a host in process says where it keeps everything"),
        }
    }

    /// The frames that said they are secret since this was last asked, oldest first
    /// ([`Options::secrets`]).
    pub fn secrets(&self) -> Vec<Secret> {
        match self.driven() {
            Host::InProcess(host) => host.secrets(),
            Host::Process(_) => self.fail("only a host in process hears its guests' frames"),
        }
    }

    /// Has the guest `guest` of a host in process hang as it next calls `method`
    /// (`package/interface#method`): nothing it sends from then on arrives.
    pub fn hang(&mut self, guest: &str, method: &str) {
        let hung = match self.driven() {
            Host::InProcess(host) => host.hang(guest, method),
            Host::Process(_) => Err("only a guest of a host in process can hang".to_owned()),
        };
        if let Err(why) = hung {
            self.fail(&why);
        }
        self.steps.push(format!("hang {guest} {method}"));
    }

    pub fn key(&mut self, chord: &str) -> String {
        self.run(&["key", chord])
    }

    /// Moves the stopped clock on, a frame at a time. A long pause runs many frames, so it may take
    /// as long as it names on top of the usual timeout.
    pub fn pause(&mut self, milliseconds: u32) {
        let words = ["pause", &milliseconds.to_string()];
        let timeout = be_tool_drive::TIMEOUT + Duration::from_millis(milliseconds.into());
        let answered = self.within(timeout, &words);
        self.answered(&words, answered);
    }

    pub fn tree(&mut self) -> String {
        self.run(&["tree"])
    }

    /// Moves the stopped clock on until `target` stays put between two steps: a sheet that
    /// has come to rest on its stop.
    pub fn wait_still(&mut self, target: &str) {
        // Read from the tree, which names it off screen too (a sheet yet to rise).
        let placed = |host: &mut Self| {
            let tree = host.tree();
            tree.lines()
                .find(|line| line.split_whitespace().any(|word| word == target))
                .and_then(|line| line.split(" at ").nth(1))
                .map(|place| {
                    place
                        .split_whitespace()
                        .take(3)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
        };
        let mut was = placed(self);
        for _ in 0..STILL_STEPS {
            self.pause(STILL_STEP);
            let now = placed(self);
            if now == was {
                return;
            }
            was = now;
        }
        self.fail(&format!(
            "{target} was still moving after {STILL_STEPS} steps of {STILL_STEP} ms"
        ));
    }

    pub fn place(&mut self, target: &str) -> (f32, f32, f32, f32) {
        let found = self.run(&["find", target]);
        let numbers: Vec<f32> = found
            .split(|character: char| {
                !character.is_ascii_digit() && character != '-' && character != '.'
            })
            .filter_map(|number| number.parse().ok())
            .collect();
        match numbers[..] {
            [x, y, width, height, ..] => (x, y, width, height),
            _ => self.fail(&format!("find answered {found:?}, not a place")),
        }
    }

    pub fn count(&mut self, text: &str) -> usize {
        self.tree()
            .lines()
            .filter(|line| line.contains(text))
            .count()
    }

    pub fn shown(&mut self, text: &str) -> bool {
        self.tree()
            .lines()
            .any(|line| beui::target::line_holds(line, text))
    }

    /// What the window shows, as the GPU drew it (`drive shot`): its width and height in
    /// pixels and its RGBA, row by row. Only a host drawing through lavapipe has one
    /// ([`Options::gpu`]).
    pub fn shot(&mut self) -> (u32, u32, Vec<u8>) {
        let words = ["shot"];
        self.steps.push(line(&words));
        match self.driven().request(&words) {
            Ok(Reply::Image {
                width,
                height,
                rgba,
            }) => (width, height, rgba),
            Ok(_) => self.fail("shot answered with something other than an image"),
            Err(error) => self.fail(&error),
        }
    }

    /// Paints the window `drive windows` numbers `window` from now on, such as a further
    /// display's, in place of the main one.
    pub fn paint_window(&mut self, window: &str) {
        self.window = Some(window.to_owned());
    }

    /// Paints only that target's area from here on. Block ids are random, so a painting that
    /// shows one, or the file tree's order by id, differs every run: crop to `#workspace.block`.
    pub fn crop(&mut self, target: &str) {
        self.crop = Some(target.to_owned());
    }

    /// Keeps the frame for the next [`HostTest::snapshot`], once every editor's loading state
    /// (`#editor.loading`) has gone. It is `drive paint`: each app's painting where the host
    /// composites it, and each preview replaced by the preview's own painting. A preview waits
    /// out its cooldown before it paints a second change, so pause for `PREVIEW_COOLDOWN` after
    /// changing a block whose preview the test looks at.
    ///
    /// The frame is painted twice, with a settle between, and the two must match: a painting
    /// that changes between two frames of a program with nothing left to do shows something
    /// that was still arriving (a hover, an animation's last step, an app's late frame), and
    /// would be a different painting on a slower machine. The test waits for what it needs, as
    /// projects/be3/guides/testing_a_gui.md, 6, says.
    pub fn record(&mut self) {
        let painted = self.paint();
        self.run(&["settle"]);
        let again = self.paint();
        if let Some(difference) = beui_paint_snapshot::difference(&painted, &again) {
            self.fail(&format!(
                "the painting is not settled: it changed between two frames ({}), so something was still arriving. Wait for it (`wait`, `wait not`) before the snapshot, or park the pointer (`leave`) if it is a hover",
                difference.description
            ));
        }
        let found = self.run(&["overflows"]);
        self.overflows.extend(found.lines().map(str::to_owned));
        match &mut self.recorded {
            Some(recorded) => recorded.append(painted),
            None => self.recorded = Some(painted),
        }
    }

    /// Adds what the window shows now to the recording, as it is: a frame of a sequence
    /// stepped one at a time (each command a stopped clock waits on runs one frame), which the
    /// next `snapshot` ends.
    pub fn record_frame(&mut self) {
        let painted = self.paint_with(false, true);
        match &mut self.recorded {
            Some(recorded) => recorded.append(painted),
            None => self.recorded = Some(painted),
        }
    }

    pub fn snapshot(&mut self, name: &str) {
        self.record();
        self.accept_recorded(name);
    }

    /// As [`HostTest::snapshot`], of the next frame as it is: for a window a test keeps from
    /// settling (the device's storage held, drive's `store hold`), which a settled painting
    /// would wait on for good.
    pub fn snapshot_unsettled(&mut self, name: &str) {
        self.record_frame();
        self.accept_recorded(name);
    }

    fn accept_recorded(&mut self, name: &str) {
        let recorded = self.recorded.take().expect("a painting was just recorded");
        beui_paint_snapshot::assert_accepted(name, &recorded, beui_paint_snapshot::HOW_TO_ACCEPT);
        let mut found = std::mem::take(&mut self.overflows);
        found.sort();
        found.dedup();
        if !found.is_empty() {
            self.fail(&format!(
                "the painting {name} shows {} element(s) out of bounds, cut off where nothing scrolls to them, drawn outside their own box, or with an outline cut while their box shows (projects/be3/guides/testing_a_gui.md, 4):\n  {}",
                found.len(),
                found.join("\n  ")
            ));
        }
    }

    /// Runs the test's program window (be-tool-wayland-window) titled `title` in the desktop's
    /// compositor, as `drive exec` runs a program: with the variables the host gives programs
    /// (`drive env`), under `--desktop` only. It runs until the host closes it or the test ends.
    pub fn open_test_window(&mut self, title: &str) {
        assert!(
            self.desktop,
            "a test window runs only in the desktop's compositor: start the host with Options::desktop"
        );
        self.steps
            .push(format!("exec $WAYLAND_TEST_WINDOW {title}"));
        let environment = self.run(&["env"]);
        let program = std::env::var("WAYLAND_TEST_WINDOW").expect(
            "WAYLAND_TEST_WINDOW names the test's program window; run these through ./scripts/buck test //projects/be3/crates/be-host-tests:test",
        );
        let mut command = std::process::Command::new(program);
        command
            .arg(title)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY");
        // It loads the Wayland client library from the test's sysroot, as the host loads its own.
        if let Ok(libraries) = std::env::var("HOST_LIBRARIES") {
            command.env("LD_LIBRARY_PATH", libraries);
        }
        for (name, value) in environment.lines().filter_map(|line| line.split_once('=')) {
            command.env(name, value);
        }
        match command.spawn() {
            Ok(child) => self.programs.push(child),
            Err(error) => self.fail(&format!("the test window did not start: {error}")),
        }
    }

    /// Says that this test has an app stop, which fails any other (`check_stopped`).
    pub fn expect_stops(&mut self) {
        self.expects_stops = true;
    }

    /// Closes the host once it has settled, so nothing is left unsaved for it to ask about, and
    /// fails unless it exits cleanly. Its programs' windows still open close first, as its
    /// session ends, and the programs with them.
    pub fn close(mut self) {
        self.run(&["settle"]);
        self.check_stopped();
        self.steps.push("close".to_owned());
        let host = self.host.take().expect("the host is still open");
        if let Err(error) = host.close() {
            self.fail(&format!("the host did not exit cleanly: {error}"));
        }
        eprintln!(
            "the host ran for {:.1}s, {} steps",
            self.started.elapsed().as_secs_f32(),
            self.steps.len()
        );
    }

    /// Sends `words`, which stop the host, as a press that closes it does: what it answers, if
    /// it answers before it exits, is not waited on. Then as `stops`.
    pub fn stops_after(mut self, words: &[&str]) -> String {
        let _ = self.driven().request(words);
        self.steps.push(line(words));
        self.stops()
    }

    /// Waits for the host to exit on its own, as it does once its root stopped, and answers
    /// its log, which says why.
    pub fn stops(mut self) -> String {
        self.steps.push("(the host exits)".to_owned());
        let host = self.host.take().expect("the host is still open");
        host.exits()
            .unwrap_or_else(|error| panic!("the host did not exit: {error}"))
    }

    fn paint(&mut self) -> Snapshot {
        self.paint_as(true)
    }

    /// Paints the window, `loaded` once no editor shows its loading placeholder, which takes
    /// frames of its own.
    fn paint_as(&mut self, loaded: bool) -> Snapshot {
        self.paint_with(loaded, false)
    }

    /// `unsettled` paints the next frame as it is (`--no-settle paint`), else the settled one.
    fn paint_with(&mut self, loaded: bool, unsettled: bool) -> Snapshot {
        if loaded {
            self.gone("#editor.loading");
        }
        let mut words = vec!["paint"];
        if unsettled {
            words.insert(0, "--no-settle");
        }
        words.extend(self.crop.as_deref());
        if let Some(window) = &self.window {
            words.extend(["in", window]);
        }
        // A replay writes the painting to the temporary directory, never where it is run from.
        let replayed = std::env::temp_dir().join("painted.paint");
        self.steps.push(line(&words).replacen(
            "paint",
            &format!("paint {}", replayed.display()),
            1,
        ));
        let painted = match self.driven().request(&words) {
            Ok(Reply::Painting(bytes)) => Painting::decode(&bytes).and_then(Snapshot::of_painting),
            Ok(_) => Err("paint answered with something other than a painting".to_owned()),
            Err(error) => Err(error),
        };
        painted.unwrap_or_else(|error| self.fail(&error))
    }

    fn driven(&self) -> &Host {
        self.host.as_ref().expect("the host is still open")
    }

    fn fail(&self, error: &str) -> ! {
        panic!("{error}\n\n{}", self.context());
    }

    fn context(&self) -> String {
        self.reported.set(true);
        let log = self
            .host
            .as_ref()
            .map(|host| {
                let tree = match host.request(&["tree"]) {
                    Ok(Reply::Text(tree)) => tree,
                    _ => "(the host did not answer)".to_owned(),
                };
                // What it is out of step with, which a wait for something another device did
                // may be waiting on, though a wait's own timeout names only what keeps it busy.
                let synced = match host.request_within(&["synced"], OUT_OF_STEP_WAIT) {
                    Ok(_) => "in step".to_owned(),
                    Err(error) => error,
                };
                format!(
                    "\n\nWhat the host shows:\n{tree}\n\nWhether it is in step with the server: {synced}\n\n{}",
                    host.log_report()
                )
            })
            .unwrap_or_default();
        let editors = self.editors.as_ref().map_or_else(String::new, |editors| {
            format!(
                "\n\nThis test's host stages only the apps {editors}. If it fails for want of another, or a painting changes because the add menu offers fewer types, add the app to this test's apps in projects/be3/crates/be-host-tests/BUCK, or remove the test from there to stage every app."
            )
        });
        format!(
            "The steps so far, which `drive -` replays against ./scripts/buck run //projects/be3/crates/be-host:dev -- --fresh:\n{}{log}{editors}",
            self.steps.join("\n")
        )
    }
}

impl HostTest {
    fn stop_programs(&mut self) {
        for mut program in self.programs.drain(..) {
            let _ = program.kill();
            let _ = program.wait();
        }
    }
}

impl Drop for HostTest {
    fn drop(&mut self) {
        self.stop_programs();
        match std::thread::panicking() {
            true if !self.reported.get() => eprintln!("\n{}", self.context()),
            true => {}
            false if self.host.is_some() => self.fail("the test ended with the host still open; end it with close(), which fails unless the host exits cleanly"),
            false => {}
        }
    }
}

fn editors_naming(text: &str) -> Vec<String> {
    let manifests = std::env::var("HOST_TEST_MANIFESTS").unwrap_or_default();
    manifests
        .split(':')
        .filter(|path| std::fs::read_to_string(path).is_ok_and(|manifest| manifest.contains(text)))
        .filter_map(|path| {
            path.split('/')
                .find_map(|part| part.strip_prefix("be-app-"))
                .map(str::to_owned)
        })
        .collect()
}

/// A pairing code as the unlock screen shows it: `XXXX-XXXX`.
fn pairing_code(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() == 9
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 => *byte == b'-',
            _ => byte.is_ascii_uppercase() || byte.is_ascii_digit(),
        })
}

/// Where the one line of the sidebar that `target` names is in `tree`, as a target. None if the
/// sidebar or a page has several.
fn row_of_the_sidebar(tree: &str, target: &str) -> Option<String> {
    let names = |line: &str| match target.starts_with('#') {
        true => line.split_whitespace().any(|word| word == target),
        false => beui::target::line_holds(line, target),
    };
    let mut pane = "";
    let mut found = std::collections::BTreeMap::<&str, &str>::new();
    for line in tree.lines() {
        if line.trim_start().starts_with("Pane ") {
            pane = line;
        }
        if names(line) && found.insert(pane, line).is_some() {
            return None;
        }
    }
    let mut found = found.into_iter();
    let (_, line) = found.find(|(pane, _)| pane.trim_start().starts_with("Pane \"Files\""))?;
    let (at, size) = line.rsplit_once(" at ")?.1.split_once(" size ")?;
    Some(format!("{at},{}", size.trim().replace('x', ",")))
}

fn missing(error: &str) -> bool {
    error.starts_with("no line of the tree contains")
        || error.starts_with("no node on screen has the test id")
}

/// The end of the log an error from `Driven::start` names (`see PATH`), which says why the host
/// stopped before it answered.
fn log_named(error: &str) -> String {
    let Some((_, path)) = error.rsplit_once("see ") else {
        return String::new();
    };
    match std::fs::read_to_string(path.trim()) {
        Ok(log) => {
            let lines: Vec<&str> = log.lines().collect();
            let tail = &lines[lines.len().saturating_sub(40)..];
            format!("\n\nThe end of its log:\n{}", tail.join("\n"))
        }
        Err(_) => String::new(),
    }
}

fn line(words: &[&str]) -> String {
    words
        .iter()
        .map(|word| {
            let plain = !word.is_empty()
                && word.chars().all(|character| {
                    character.is_ascii_alphanumeric() || "#._-,/=".contains(character)
                });
            match plain {
                true => (*word).to_owned(),
                false => format!("'{}'", word.replace('\'', "'\\''")),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests;
