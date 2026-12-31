use std::future::Future;
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use be_block_client::{Clock, Peer};
use be_block_content::ObjectId;
use be_block_content::presence::{ChannelKind, PresenceKind};
use be_block_protocol::ClientId;
use be_block_store::ObjectStore;
use be_lib_datetime::DateTime;
use be_type_terminal::{
    Terminal, TerminalContent, TerminalHost, TerminalMessage, TerminalShell, TerminalSize,
};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

use crate::replica::Session;
use crate::session::Unconnected;
use crate::tracker::Sources;

mod document;

use be_tool_terminal_emulator::Emulator;

const DEFAULT_SIZE: TerminalSize = TerminalSize { cols: 80, rows: 24 };
const READ_CHUNK: usize = 16 * 1024;
const LONGEST_RETRY: Duration = Duration::from_secs(30);

/// How long until a server of another build is asked again, as the app does: only an update of
/// either mends that.
const OTHER_BUILD_RETRY: Duration = Duration::from_secs(5 * 60);
/// How often a host that isn't writing claims the session's lease: holding the lease is the
/// lock between hosts, and a claim takes it at once, so a host first waits on a new holder's
/// presence to say whether it is another host before taking the lease from it.
pub(crate) const CLAIM_INTERVAL: Duration = Duration::from_secs(3);
/// The most messages a host keeps while it holds the lease but has yet to take over
/// (`Host::held`): the oldest go first.
const MOST_HELD: usize = 256;
/// How long a host waits on a new holder whose presence has not arrived before claiming
/// anyway: every replica sends its presence to each client it sees join, so this is only for
/// one that never does. It is also how long it leaves the lease to another host before it by
/// client that does not take it, one connected but stuck.
pub(crate) const UNHEARD_HOLDER: Duration = Duration::from_secs(30);

type Hosted<S> = Session<S, TerminalContent>;

#[derive(Clone, Debug, Default)]
pub struct HostOptions {
    pub command: Vec<String>,
    pub machine: String,
    pub user: String,
    /// A file the host keeps its standing in (`BE3_TERMINAL_STATUS`): `connecting` and since
    /// when (seconds since the epoch), `connected`, or `offline` and why, so whoever installed
    /// it can tell a working host from one whose token was revoked or whose connecting hangs.
    pub status: Option<std::path::PathBuf>,
}

impl HostOptions {
    pub fn here(command: Vec<String>) -> Self {
        let machine = ["HOSTNAME", "COMPUTERNAME"]
            .into_iter()
            .find_map(|name| std::env::var(name).ok())
            .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "this machine".to_owned());
        let user = ["USER", "USERNAME"]
            .into_iter()
            .find_map(|name| std::env::var(name).ok())
            .unwrap_or_default();
        let status = std::env::var_os("BE3_TERMINAL_STATUS")
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from);
        Self {
            command,
            machine,
            user,
            status,
        }
    }
}

/// Where a host stands with the session's lease (`Host::standing`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// Not in the session yet.
    Starting,
    /// Another holds the lease, which it claims once it is due (`Claim`).
    Waiting,
    /// Another terminal host holds the lease, so it does not claim it.
    StandingBy,
    /// It holds the lease and writes the terminal.
    Writing,
}

enum Event {
    Output(u64, Vec<u8>),
    Ended(u64),
}

struct Shell {
    id: u64,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

pub struct Host {
    options: HostOptions,
    size: TerminalSize,
    shell: Option<Shell>,
    record: Option<TerminalShell>,
    emulator: Emulator,
    writing: bool,
    dirty: bool,
    /// What viewers sent it (`TerminalMessage`s) that it holds the lease for but has yet to
    /// write the terminal for: answered once it takes over (`pass_held`).
    held: Vec<Vec<u8>>,
    sender: mpsc::UnboundedSender<Event>,
    events: mpsc::UnboundedReceiver<Event>,
    /// What claiming the lease is timed on.
    clock: Clock,
    /// Where it stands, sent again on each step it takes.
    standing: watch::Sender<Standing>,
    /// How many times it claimed the lease.
    claims: watch::Sender<u64>,
}

enum Ended {
    Shutdown,
    Refused(String),
    Disconnected(String),
}

impl Host {
    pub fn new(options: HostOptions) -> Result<Self, String> {
        let (sender, events) = mpsc::unbounded_channel();
        Ok(Self {
            options,
            size: DEFAULT_SIZE,
            shell: None,
            record: None,
            emulator: Emulator::new(DEFAULT_SIZE)?,
            writing: false,
            dirty: false,
            held: Vec::new(),
            sender,
            events,
            clock: Clock::real(),
            standing: watch::Sender::new(Standing::Starting),
            claims: watch::Sender::new(0),
        })
    }

    /// Times claiming the lease on `clock` rather than the system's, for a test to move.
    pub fn on_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// Where the host stands with the session's lease, sent again each time it steps.
    pub fn standing(&self) -> watch::Receiver<Standing> {
        self.standing.subscribe()
    }

    /// How many times the host claimed the session's lease.
    pub fn claims(&self) -> watch::Receiver<u64> {
        self.claims.subscribe()
    }

    pub async fn run<S: ObjectStore + 'static>(
        &mut self,
        connect: impl AsyncFn() -> Result<(Arc<Peer<S>>, Uuid), Unconnected>,
        sources: &Sources,
        shutdown: impl Future<Output = ()>,
    ) -> Result<(), String> {
        let mut shutdown = std::pin::pin!(shutdown);
        let mut retry = Duration::from_secs(1);
        let mut connected = false;
        loop {
            let since = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_secs());
            self.report(&format!("connecting {since}"));
            let mut other_build = false;
            let ended = match connect().await {
                Ok((peer, block)) => {
                    connected = true;
                    self.report("connected");
                    let connection = peer.connection();
                    let ended = self.serve(peer, block, sources(), shutdown.as_mut()).await;
                    // What is still under way of the session holds it.
                    connection.close();
                    ended
                }
                Err(error) if !connected => {
                    self.report(&format!("offline {}", error.why));
                    return Err(error.why);
                }
                Err(error) => {
                    other_build = error.other_build;
                    Ended::Refused(error.why)
                }
            };
            if let Ended::Refused(error) | Ended::Disconnected(error) = &ended {
                self.report(&format!("offline {error}"));
            }
            let error = match ended {
                Ended::Shutdown => return Ok(()),
                Ended::Refused(error) => error,
                Ended::Disconnected(error) => {
                    retry = Duration::from_secs(1);
                    error
                }
            };
            let wait = match other_build {
                true => OTHER_BUILD_RETRY,
                false => retry,
            };
            eprintln!(
                "be: {error}; connecting again in {}s, with the shell kept running",
                wait.as_secs()
            );
            let wait = tokio::time::sleep(wait);
            tokio::pin!(wait);
            loop {
                tokio::select! {
                    () = &mut wait => break,
                    () = shutdown.as_mut() => return Ok(()),
                    Some(event) = self.events.recv() => self.take(event),
                }
            }
            retry = (retry * 2).min(LONGEST_RETRY);
        }
    }

    /// Writes the host's standing to its status file, if it keeps one.
    fn report(&self, standing: &str) {
        if let Some(path) = &self.options.status {
            let line = standing.lines().next().unwrap_or_default();
            let _ = std::fs::write(path, format!("{line}\n"));
        }
    }

    pub async fn serve_until<S: ObjectStore + 'static>(
        &mut self,
        peer: Arc<Peer<S>>,
        block: Uuid,
        sources: Vec<be_block_type_host::Source>,
        shutdown: impl Future<Output = ()>,
    ) -> Result<(), String> {
        let shutdown = std::pin::pin!(shutdown);
        match self.serve(peer, block, sources, shutdown).await {
            Ended::Shutdown => Ok(()),
            Ended::Refused(error) | Ended::Disconnected(error) => Err(error),
        }
    }

    async fn serve<S: ObjectStore + 'static>(
        &mut self,
        peer: Arc<Peer<S>>,
        block: Uuid,
        sources: Vec<be_block_type_host::Source>,
        mut shutdown: std::pin::Pin<&mut impl Future<Output = ()>>,
    ) -> Ended {
        let shown = TerminalHost {
            machine: self.options.machine.clone(),
            user: self.options.user.clone(),
        };
        let presence = shown.encoded();
        // Shown from the opening on, so whoever hears this session's presence in full
        // (`Session::heard`) knows at once whether it is a host.
        let opened = Hosted::open(peer, block, sources, vec![(TerminalHost::ID, presence)]).await;
        let mut session = match opened {
            Ok(session) => session,
            Err(error) => return Ended::Refused(error),
        };
        eprintln!("be: hosting a terminal for block {block}");
        self.writing = false;
        let now = self.clock.now();
        let mut claim = Claim {
            holder: None,
            since: now,
            unheard: None,
            waits: 0,
            blocked: None,
            at: now,
        };
        let outcome = loop {
            if let Err(error) = self.step(&mut session, &mut claim).await {
                break Err(error);
            }
            let claiming = !session.is_holder() && !standing_by(&session);
            let next = claim.due().max(self.clock.now());
            let due = self.clock.sleep_until(next);
            tokio::select! {
                () = shutdown.as_mut() => break Ok(()),
                woken = session.next() => {
                    if let Err(error) = session.handle(woken).await {
                        break Err(error);
                    }
                    if let Err(error) = self.answer(&mut session) {
                        break Err(error);
                    }
                }
                Some(event) = self.events.recv() => {
                    self.take(event);
                    while let Ok(event) = self.events.try_recv() {
                        self.take(event);
                    }
                }
                () = due, if claiming => {}
            }
        };
        match outcome {
            Ok(()) => {
                if session.is_holder() && self.writing {
                    self.write(&mut session);
                }
                session.show(TerminalHost::ID, None);
                session.settle().await;
                session.close().await;
                Ended::Shutdown
            }
            Err(error) => match session.lost_access() {
                true => Ended::Refused(error),
                false => Ended::Disconnected(error),
            },
        }
    }

    async fn step<S: ObjectStore + 'static>(
        &mut self,
        session: &mut Hosted<S>,
        claim: &mut Claim,
    ) -> Result<(), String> {
        if !session.is_holder() {
            if self.writing {
                eprintln!("be: another client took over the terminal; standing by");
                self.writing = false;
            }
            let now = self.clock.now();
            let holder = session.holder();
            if holder != claim.holder {
                claim.holder = holder;
                claim.since = now;
                claim.unheard = holder.map(|_| now + UNHEARD_HOLDER);
                claim.blocked = None;
            }
            // Hosts that all hear a holder that is none of them would claim at once together and
            // take the lease from each other. They go in turn by client, among the members that
            // may hold the lease (`Session::editors`): one a host's claims never move, with view
            // access only, holds no other off. A host leaves the lease to another host before it
            // that is there, which claims instead, for `UNHEARD_HOLDER` at most, and waits
            // `CLAIM_INTERVAL` for each member before it not heard from yet, which may be a host:
            // a session shows its presence from its opening, so one heard in full that shows no
            // `TerminalHost` is none. Nor does it claim at once before it has heard every member:
            // one it has not may hold the lease already by a claim it has yet to hear.
            let client = session.client();
            let editors = session.editors();
            let before = |member: ClientId| {
                Some(member) != holder
                    && client.is_some_and(|client| member < client)
                    && editors.contains(&member)
            };
            let host_before = session
                .presence()
                .iter()
                .any(|peer| peer.kind == TerminalHost::ID && before(peer.client));
            claim.blocked = match host_before {
                true => claim.blocked.or(Some(now)),
                false => None,
            };
            let unheard = |member: &ClientId| Some(*member) != client && !session.heard(*member);
            let others = editors
                .iter()
                .filter(|member| before(**member) && unheard(member))
                .count();
            let all_heard = !editors.iter().any(unheard);
            claim.waits = others.max(usize::from(!all_heard)) as u32;
            // Once the new holder's presence arrives it says at once whether to stand by.
            if holder.is_some_and(|holder| session.heard(holder)) {
                claim.unheard = None;
            }
            if !standing_by(session) && now >= claim.due() {
                claim.at = now + CLAIM_INTERVAL;
                self.claims.send_modify(|claims| *claims += 1);
                session.claim();
                session.settle().await;
            }
            if !session.is_holder() {
                self.standing.send_replace(match standing_by(session) {
                    true => Standing::StandingBy,
                    false => Standing::Waiting,
                });
                return Ok(());
            }
        }
        // A host that held the lease before this one may have written the terminal after this
        // one took it over, its edits sent before it heard of the claim but ordered after this
        // one's, naming itself the host again: the viewers would type to it while it stands by.
        // So the holder takes over again whenever the terminal names another host.
        if !self.writing || !named_host(session) {
            self.take_over(session)?;
        }
        self.pass_held(session)?;
        if self.dirty {
            self.write(session);
        }
        session.settle().await;
        self.standing.send_replace(Standing::Writing);
        Ok(())
    }

    fn take_over<S: ObjectStore + 'static>(
        &mut self,
        session: &mut Hosted<S>,
    ) -> Result<(), String> {
        let client = session.client();
        let Some(document) = session.content() else {
            return Ok(());
        };
        let recorded = document.field(ObjectId::ROOT, Terminal::SHELL);
        // One still writing takes over again only to name itself the host once more, which
        // another wrote over: its shell runs on, so nothing is restored (`step`).
        let ours = self.shell.is_some()
            && (self.writing
                || recorded.map(|shell| shell.id) == self.record.map(|shell| shell.id));
        let mut changes = Vec::new();
        if !ours {
            let empty = document.ids(ObjectId::ROOT, Terminal::HISTORY).is_empty()
                && document.ids(ObjectId::ROOT, Terminal::SCREEN).is_empty();
            let marker = (!empty).then(|| format!("Restored session: {}", now_utc()));
            changes = document::retire(document, marker);
        }
        if document.field(ObjectId::ROOT, Terminal::HOST) != client {
            changes.push(Terminal::HOST.set(ObjectId::ROOT, &client));
        }
        if self.shell.is_none() {
            let size = document.field(ObjectId::ROOT, Terminal::SIZE);
            if size.cols > 0 && size.rows > 0 {
                self.size = size;
            }
        }
        for edit in document::edits(changes) {
            session.edit(edit);
        }
        self.writing = true;
        self.dirty = true;
        if self.shell.is_none() {
            self.emulator.reset(self.size);
            self.start_shell()?;
        }
        Ok(())
    }

    fn write<S: ObjectStore + 'static>(&mut self, session: &mut Hosted<S>) {
        let Some(document) = session.content() else {
            return;
        };
        self.dirty = false;
        let (returned, scrolled) = self.emulator.take_scrolled();
        let shown = self.emulator.shown();
        let changes = document::sync(document, &returned, scrolled, &shown, self.record);
        for edit in document::edits(changes) {
            session.edit(edit);
        }
    }

    fn answer<S: ObjectStore + 'static>(&mut self, session: &mut Hosted<S>) -> Result<(), String> {
        // Only a member that may edit types into the shell, and only what such a member sent is
        // passed on: a host passing a message on sends it as itself (`pass_held`).
        let editors = session.editors();
        self.held.extend(
            session
                .take_messages()
                .into_iter()
                .filter(|message| {
                    message.channel == TerminalMessage::ID && editors.contains(&message.from)
                })
                .map(|message| message.payload),
        );
        let over = self.held.len().saturating_sub(MOST_HELD);
        self.held.drain(..over);
        self.pass_held(session)
    }

    /// Answers what viewers sent while it writes the terminal. Viewers send to the host the
    /// terminal names, which may have just lost the lease, or not have taken over yet though
    /// it holds it, around a handover: so one that does not write passes what it was sent on
    /// to the terminal host that holds the lease, keeps it while it holds the lease itself
    /// (answered once it takes over) or the holder's presence has not arrived, and drops it
    /// only while no one holds it.
    fn pass_held<S: ObjectStore + 'static>(
        &mut self,
        session: &mut Hosted<S>,
    ) -> Result<(), String> {
        if self.held.is_empty() {
            return Ok(());
        }
        // It may have lost the lease in the wake that brought these, before `step` heard it.
        if self.writing && session.is_holder() {
            for payload in std::mem::take(&mut self.held) {
                if let Some(decoded) = TerminalMessage::decoded(&payload) {
                    self.receive(session, decoded)?;
                }
            }
            return Ok(());
        }
        if session.is_holder() {
            return Ok(());
        }
        let Some(holder) = session.holder() else {
            self.held.clear();
            return Ok(());
        };
        // A holder whose presence has not arrived yet may be the host that writes: what was
        // sent is kept until it shows itself one, which wakes this to pass it on.
        if !standing_by(session) {
            return Ok(());
        }
        for payload in std::mem::take(&mut self.held) {
            session.send(Some(holder), TerminalMessage::ID, payload);
        }
        Ok(())
    }

    fn receive<S: ObjectStore + 'static>(
        &mut self,
        session: &mut Hosted<S>,
        message: TerminalMessage,
    ) -> Result<(), String> {
        if let TerminalMessage::Resize(size) = message {
            self.resize(size);
            return Ok(());
        }
        if self.shell.is_none() {
            self.write(session);
            if let Some(document) = session.content() {
                let changes = document::retire(document, None);
                for edit in document::edits(changes) {
                    session.edit(edit);
                }
            }
            self.emulator.reset(self.size);
            return self.start_shell();
        }
        let bytes = match &message {
            TerminalMessage::Key(key) => self.emulator.key(key),
            TerminalMessage::Paste(text) => self.emulator.paste(text),
            TerminalMessage::Wheel(wheel) => self.emulator.wheel(wheel),
            TerminalMessage::Resize(_) => Vec::new(),
        };
        self.type_into(&bytes);
        Ok(())
    }

    fn type_into(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if let Some(shell) = &mut self.shell {
            let _ = shell.writer.write_all(bytes);
            let _ = shell.writer.flush();
        }
    }

    fn take(&mut self, event: Event) {
        match event {
            Event::Output(shell, bytes) => {
                if self.shell.as_ref().map(|running| running.id) != Some(shell) {
                    return;
                }
                self.emulator.feed(&bytes);
                let replies = self.emulator.take_replies();
                self.type_into(&replies);
                self.dirty = true;
            }
            Event::Ended(shell) => {
                let Some(running) = self.shell.take_if(|running| running.id == shell) else {
                    return;
                };
                let mut child = running.child;
                let status = child.wait().ok().map(|status| status.exit_code());
                self.record = Some(TerminalShell {
                    id: shell,
                    running: false,
                    status,
                });
                self.dirty = true;
            }
        }
    }

    fn resize(&mut self, size: TerminalSize) {
        let size = TerminalSize {
            cols: size.cols.max(1),
            rows: size.rows.max(1),
        };
        if size == self.size {
            return;
        }
        self.size = size;
        self.emulator.resize(size);
        if let Some(shell) = &self.shell {
            let _ = shell.master.resize(pty_size(size));
        }
        self.dirty = true;
    }

    fn start_shell(&mut self) -> Result<(), String> {
        let pair = native_pty_system()
            .openpty(pty_size(self.size))
            .map_err(|error| format!("could not open a terminal: {error}"))?;
        let mut command = match self.options.command.split_first() {
            Some((program, arguments)) => {
                let mut command = CommandBuilder::new(program);
                command.args(arguments);
                command
            }
            None => CommandBuilder::new_default_prog(),
        };
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            command.cwd(home);
        }
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| format!("could not start the shell: {error}"))?;
        drop(pair.slave);
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| format!("could not read the terminal: {error}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| format!("could not write to the terminal: {error}"))?;
        let id = Uuid::new_v4().as_u64_pair().0;
        read(reader, id, self.sender.clone());
        self.shell = Some(Shell {
            id,
            master: pair.master,
            writer,
            child,
        });
        self.record = Some(TerminalShell {
            id,
            running: true,
            status: None,
        });
        self.dirty = true;
        Ok(())
    }
}

/// When a host that isn't writing next claims the lease, and the holder it
/// last saw: a new holder's presence may not have reached it yet.
struct Claim {
    holder: Option<ClientId>,
    /// When it first saw this holder.
    since: Duration,
    /// Until when the host waits on the holder's presence, while it has not arrived: once it
    /// does it says at once whether the holder is another host.
    unheard: Option<Duration>,
    /// How many `CLAIM_INTERVAL`s from `since` it puts off claiming from this holder: one for
    /// each member before it by client not heard from yet, which may be another host, and at
    /// least one while any member is unheard.
    waits: u32,
    /// Since when another host before it by client has been there under this holder, which
    /// claims instead: it waits on that one `UNHEARD_HOLDER` at most.
    blocked: Option<Duration>,
    /// When the host may claim again after its last claim.
    at: Duration,
}

impl Claim {
    fn due(&self) -> Duration {
        [
            Some(self.at),
            self.unheard,
            Some(self.since + CLAIM_INTERVAL * self.waits),
            self.blocked.map(|blocked| blocked + UNHEARD_HOLDER),
        ]
        .into_iter()
        .flatten()
        .max()
        .unwrap_or(self.at)
    }
}

/// Whether the terminal names this session's client its host, or has no content yet to say.
fn named_host<S: ObjectStore + 'static>(session: &Hosted<S>) -> bool {
    session
        .content()
        .is_none_or(|document| document.field(ObjectId::ROOT, Terminal::HOST) == session.client())
}

/// Another host holds the lease, so this one waits instead of claiming: a
/// claim takes the lease at once, and two hosts claiming in turn would pass
/// it back and forth.
fn standing_by<S: ObjectStore + 'static>(session: &Hosted<S>) -> bool {
    let Some(owner) = session.holder() else {
        return false;
    };
    session
        .presence()
        .iter()
        .any(|peer| peer.client == owner && peer.kind == TerminalHost::ID)
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(shell) = &mut self.shell {
            let _ = shell.child.kill();
        }
    }
}

fn read(mut reader: Box<dyn Read + Send>, shell: u64, events: mpsc::UnboundedSender<Event>) {
    std::thread::spawn(move || {
        let mut buffer = vec![0u8; READ_CHUNK];
        while let Ok(read) = reader.read(&mut buffer) {
            if read == 0
                || events
                    .send(Event::Output(shell, buffer[..read].to_vec()))
                    .is_err()
            {
                break;
            }
        }
        let _ = events.send(Event::Ended(shell));
    });
}

fn pty_size(size: TerminalSize) -> PtySize {
    PtySize {
        rows: size.rows,
        cols: size.cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn now_utc() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs()) as i64;
    format!("{} UTC", DateTime::from_unix(seconds).iso())
}
