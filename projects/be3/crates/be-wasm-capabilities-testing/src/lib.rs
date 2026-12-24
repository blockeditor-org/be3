//! A guest that uses the capabilities its spawner grants it (be3:capabilities), for be-wasm-sandbox-host's tests. Its spawner
//! sends it commands as frames of their own (`RUN` and a command's words), which no be-wasm-ops
//! frame begins with; it runs each as a task and sends back one report frame for it, `failed` and
//! why if it failed. Every other frame is its executor's, which carries its capability calls; the
//! host answers those at the instance's end, so its spawner sees only the commands and reports.
//!
//! - `socket URL`: opens a WebSocket to URL with the header `be3-test: granted`, sends `hello`
//!   and reports what it heard back, `heard TEXT`;
//! - `listen URL`: opens a WebSocket to URL and, without asking whether it opened, reports what
//!   its next message is, `heard TEXT`, or that it ended, `ended` or `failed` and why;
//! - `pure NAME`: spawns the module it holds as NAME, an echo guest, as a pure guest, waits for it
//!   to answer `hello`, and reports `echoed hello`;
//! - `granting timers`: spawns itself, a module it need not hold, granted timers, and reports
//!   `spawned`, or why not;
//! - `hang NAME`: spawns the module it holds as NAME, an echo guest, as a pure guest, waits for it
//!   to start, sends it the echo guest's `hang` and reports `hanging`, keeping the instance
//!   mid-step until `let-go`, which drops it (and a request `hold-fetch` keeps and the instance `below` does)
//!   and reports `let go`;
//! - `below GRANT COMMAND`: runs COMMAND in an instance of itself granted `net`, `audio`, the
//!   directory `below` of its own (`files`) or the platform extension GRANT names, spawned once
//!   and kept, and reports what it reported;
//! - `grow BYTES`: sleeps, then takes BYTES more bytes in the step its host runs for it alone, and
//!   reports `grew`;
//! - `open NAME`: opens `/data/NAME`, keeps it open and reports `open`;
//! - `check ...` (`checks::command`): runs one of the checks of the sandbox it holds, or has an
//!   instance of itself run it, and reports `passed` or why it failed;
//! - `drain URL`: opens a WebSocket to URL and takes every message it hears until it ends,
//!   reporting `heard COUNT then ended` or `heard COUNT then failed WHY`;
//! - `sends COUNT BYTES URL`: opens a WebSocket to URL and, without waiting for it to open, sends
//!   COUNT messages of BYTES bytes at once, reporting how the last was answered, `sent` or
//!   `refused WHY`, and keeping the socket and the rest waiting;
//! - `drop-fetch URL`: starts a GET of URL and drops it in the same step, reporting `dropped`;
//! - `hold-fetch URL`: starts a GET of URL and keeps it waiting, reporting `fetching`, until
//!   `let-go` drops it;
//! - `fetch URL`: GETs URL with the same header and reports `fetched STATUS BODY`;
//! - `fetch-bad URL`: GETs URL with a header whose value holds a line break, which no request
//!   may send, and reports what it fetched or `failed` and why;
//! - `hold URL`: opens a WebSocket to URL, reports `holding` once it opened and keeps it open;
//! - `hear`: reports what the socket `hold` keeps hears next, as `listen` does;
//! - `panic`: panics, which stops the guest;
//! - `play FRAMES`: opens a sound stream of mono at 8 kHz, writes FRAMES frames rising from 0
//!   towards 1, waits for them to play and reports `played FRAMES` as the stream counts them;
//! - `sleep MILLISECONDS`: sleeps that long on its host's frame clock, which WASI reads to it as
//!   its monotonic one, and reports `slept` once that clock has passed it;
//! - `now`: reports `now NANOSECONDS`, WASI's monotonic clock as it reads it;
//! - `file NAME TEXT`: writes TEXT to `/data/NAME`, reads it back and reports `wrote TEXT`;
//! - `read NAME`: reads `/data/NAME` and reports `read TEXT`;
//! - `serve NAME`: serves the shelf (be-wasm-interface-test) by NAME to another instance
//!   (`Grant::Sibling`): it answers what a book's cover is with its title and leaves every
//!   `restocked` and `shelve` waiting, until the grant ends, when it reports
//!   `served, COUNT waiting: WHY`; its books have one page each, and it closes one read past it;
//! - `cover NAME TITLE`: asks what it holds as NAME, which it then keeps, for the cover of TITLE,
//!   and reports `covers TITLE`;
//! - `restock NAME`: waits for the shelf it holds as NAME to be restocked;
//! - `shelve NAME`: puts a book on it, and waits for the answer;
//! - `shelve-last NAME`: puts a book on it and reports `asked` in the same step, waiting for no
//!   answer;
//! - `pages NAME`: hears a book's pages from it as a stream, and reports `heard COUNT pages`;
//! - `read-book NAME AT`: reads the page AT of the one book of it that it opened and keeps, and
//!   reports `read it`, or `no page`;
//! - `nap NAME`: sleeps under what it holds as NAME, which its own host answers, and reports
//!   `slept`;
//! - `toil`: works in every step of its own from now on, and reports `toiling` first;
//! - `let-go-of NAME`: drops what it holds as NAME, or serves by it, and reports `let go`;
//! - `large NAME BYTES`: writes BYTES bytes that differ from one to the next to `/data/NAME`, in
//!   one call, reads them back in one, and reports `wrote BYTES bytes` if they came back intact.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use be_wasm_capabilities_api::{
    audio::{Format, guest as audio},
    net::{Header, Request, guest as net},
    timers::guest as timers,
};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::{
    OpError, Outcome,
    guest::{Executor, Serve},
};
use be_wasm_sandbox_api::{
    held::guest::Held,
    sandbox::{Config, ExtensionGrant, Grant, Module, guest::Instance},
};

pub mod checks;
mod shelf;
pub mod unruly;

/// Its module's name among the shipped files.
pub const ENTRY: &str = "capabilities.wasm";

/// What a command frame begins with.
pub const RUN: &[u8] = b"run ";

/// The header it sends with its socket and its request, which a test's server echoes.
pub const HEADER: (&str, &str) = ("be3-test", "granted");

/// A call its spawner may start (`be_wasm_ops::FrameHead::Start`, no arguments): it sleeps until the
/// monotonic clock's start, under the spawner's op, and answers with what the sleep answered
/// (`Ok(())`, or why not).
pub const SLEEP_UNDER: be_wasm_ops::MethodId =
    be_wasm_ops::method_id("be3:capabilities-testing/sleep-under");

/// A command frame: `RUN` and `command`.
pub fn command(command: &str) -> Vec<u8> {
    [RUN, command.as_bytes()].concat()
}

const CHECK: &[u8] = b"check ";

type Reports = Rc<RefCell<Vec<Vec<u8>>>>;

thread_local! {
    /// The instance `below` runs its commands in.
    static BELOW: RefCell<Option<Rc<Instance>>> = const { RefCell::new(None) };
    /// The module `hang` keeps mid-step, until `let-go`.
    static HANGING: RefCell<Option<Instance>> = const { RefCell::new(None) };
    /// The request `hold-fetch` keeps waiting, until `let-go`.
    static FETCHING: RefCell<Option<Box<dyn std::any::Any>>> = const { RefCell::new(None) };
    /// The socket `hold` keeps open.
    static HELD: RefCell<Option<Rc<net::Socket>>> = const { RefCell::new(None) };
    /// What it holds of other instances, by name, which `cover` keeps.
    static SHELVES: RefCell<BTreeMap<String, Rc<Held>>> = const { RefCell::new(BTreeMap::new()) };
    /// The book of each `read-book` keeps open.
    static BOOKS: RefCell<BTreeMap<String, Rc<shelf::guest::Book>>> =
        const { RefCell::new(BTreeMap::new()) };
    /// The file `open` keeps open.
    static OPEN: RefCell<Option<std::fs::File>> = const { RefCell::new(None) };
}

pub struct Capable {
    executor: Executor,
    reports: Reports,
}

impl Guest for Capable {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let guest = Self {
            executor: Executor::new(Box::new(|_, started| match started.method {
                SLEEP_UNDER => {
                    // Started under the spawner's op, as an editor's calls run under its editor's.
                    let slept =
                        be_wasm_ops::guest::with_parent(started.op, || timers::sleep_until(0));
                    Serve::Later(Box::pin(async move {
                        Outcome::returned(&format!("{:?}", slept.await))
                    }))
                }
                _ => Serve::Done(Outcome::Err(OpError::Unsupported)),
            })),
            reports: Reports::default(),
        };
        // Work done outside a step (`enter`) asks for one to send its frames.
        guest.executor.set_waker(move || waker.wake());
        Ok(guest)
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        let (commands, frames): (Vec<_>, Vec<_>) = inbound
            .into_iter()
            .partition(|frame| frame.starts_with(RUN));
        for command in commands {
            let command = command[RUN.len()..].to_vec();
            let reports = Rc::clone(&self.reports);
            self.executor.enter(|| {
                be_wasm_ops::guest::spawn(async move {
                    let report = match command.strip_prefix(CHECK) {
                        Some(words) => checks::asked(words).await,
                        None => run(&String::from_utf8_lossy(&command)).await,
                    };
                    let report = report.unwrap_or_else(|why| format!("failed {why}"));
                    reports.borrow_mut().push(report.into_bytes());
                });
            });
        }
        self.executor.step(frames, outbound)?;
        outbound.append(&mut self.reports.borrow_mut());
        Ok(Flow::Running)
    }
}

fn header() -> Vec<Header> {
    vec![Header {
        name: HEADER.0.to_owned(),
        value: HEADER.1.to_owned(),
    }]
}

/// What `instance`, one of this guest, reports of the command `frame`.
pub async fn reported(instance: &Instance, frame: Vec<u8>) -> Result<String, String> {
    instance
        .send(vec![frame])
        .await
        .map_err(|error| format!("{error:?}"))?;
    heard(instance).await
}

/// The next report of `instance`, one of this guest.
pub(crate) async fn heard(instance: &Instance) -> Result<String, String> {
    loop {
        let frames = instance
            .next()
            .await
            .map_err(|error| format!("{error:?}"))??;
        if let Some(frame) = frames.first() {
            return Ok(String::from_utf8_lossy(frame).into_owned());
        }
    }
}

/// What `command` reports in the instance of this guest `below` keeps.
async fn below(grant: &str, command: &str) -> Result<String, String> {
    let grant = match grant {
        "net" => Grant::Net,
        "audio" => Grant::Audio,
        "files" => Grant::Files("below".to_owned()),
        name => Grant::Extension(ExtensionGrant {
            name: name.to_owned(),
            shell: false,
        }),
    };
    let kept = BELOW.with_borrow_mut(|below| {
        Rc::clone(below.get_or_insert_with(|| {
            Rc::new(Instance::new(
                Module::Named(ENTRY.to_owned()),
                Config {
                    name: "below".to_owned(),
                    memory_limit: 1 << 30,
                    grants: vec![grant],
                    between_passes: false,
                    pure: None,
                },
            ))
        }))
    });
    reported(&kept, self::command(command)).await
}

/// Runs `call` under what this guest holds as `name`, which it keeps.
fn under<T>(name: &str, call: impl FnOnce() -> T) -> T {
    let held = SHELVES.with_borrow_mut(|shelves| {
        let held = shelves.entry(name.to_owned());
        Rc::clone(held.or_insert_with(|| Rc::new(Held::new(name.to_owned()))))
    });
    be_wasm_ops::guest::with_parent(held.op(), call)
}

/// What `socket` hears next.
async fn next_of(socket: &net::Socket) -> Result<String, String> {
    let next = socket
        .next()
        .await
        .map_err(|error| format!("{error:?}"))??;
    Ok(next.map_or_else(
        || "ended".to_owned(),
        |heard| format!("heard {}", String::from_utf8_lossy(&heard)),
    ))
}

async fn run(command: &str) -> Result<String, String> {
    if let Some((grant, command)) = command
        .strip_prefix("below ")
        .and_then(|below| below.split_once(' '))
    {
        return below(grant, command).await;
    }
    let words: Vec<&str> = command.splitn(3, ' ').collect();
    match words.as_slice() {
        ["socket", url] => {
            let socket = net::Socket::new(url.to_string(), header());
            socket
                .opened()
                .await
                .map_err(|error| format!("{error:?}"))??;
            socket
                .send(b"hello".to_vec())
                .await
                .map_err(|error| format!("{error:?}"))??;
            let heard = socket
                .next()
                .await
                .map_err(|error| format!("{error:?}"))??;
            let heard = heard.ok_or_else(|| "the socket closed".to_owned())?;
            Ok(format!("heard {}", String::from_utf8_lossy(&heard)))
        }
        ["listen", url] => {
            let socket = net::Socket::new(url.to_string(), header());
            next_of(&socket).await
        }
        ["drain", url] => {
            let socket = net::Socket::new(url.to_string(), header());
            let mut heard = 0;
            loop {
                match socket.next().await.map_err(|error| format!("{error:?}"))? {
                    Ok(Some(_)) => heard += 1,
                    Ok(None) => return Ok(format!("heard {heard} then ended")),
                    Err(why) => return Ok(format!("heard {heard} then failed {why}")),
                }
            }
        }
        ["sends", count, rest] => {
            let count: usize = count.parse().map_err(|_| "not a number")?;
            let (bytes, url) = rest.split_once(' ').ok_or("no URL")?;
            let bytes: usize = bytes.parse().map_err(|_| "not a number")?;
            let socket = net::Socket::new(url.to_string(), header());
            // Each started at once, the last awaited: the ones before it wait on the socket.
            let mut sends: Vec<_> = (0..count).map(|_| socket.send(vec![0; bytes])).collect();
            let last = sends.pop().ok_or("no sends")?;
            let sent = last.await.map_err(|error| format!("{error:?}"))?;
            std::mem::forget(sends);
            std::mem::forget(socket);
            match sent {
                Ok(()) => Ok("sent".to_owned()),
                Err(why) => Ok(format!("refused {why}")),
            }
        }
        ["drop-fetch", url] => {
            drop(net::fetch(Request {
                method: "GET".to_owned(),
                url: url.to_string(),
                headers: header(),
                body: Vec::new(),
                limit: 1024,
                cookies: false,
            }));
            Ok("dropped".to_owned())
        }
        ["hold-fetch", url] => {
            let fetching = net::fetch(Request {
                method: "GET".to_owned(),
                url: url.to_string(),
                headers: header(),
                body: Vec::new(),
                limit: 1024,
                cookies: false,
            });
            FETCHING.set(Some(Box::new(fetching)));
            Ok("fetching".to_owned())
        }
        ["pure", name] => {
            let instance = Instance::new(Module::Named(name.to_string()), checks::pure());
            checks::echoes(&instance).await?;
            Ok("echoed hello".to_owned())
        }
        ["granting", "timers"] => {
            let config = Config {
                grants: vec![Grant::Timers],
                pure: None,
                ..checks::pure()
            };
            Instance::new(Module::Named(ENTRY.to_owned()), config)
                .started()
                .await
                .map_err(|error| format!("{error:?}"))??;
            Ok("spawned".to_owned())
        }
        ["hang", name] => {
            let instance = Instance::new(Module::Named(name.to_string()), checks::pure());
            instance
                .started()
                .await
                .map_err(|error| format!("{error:?}"))??;
            instance
                .send(vec![b"hang".to_vec()])
                .await
                .map_err(|error| format!("{error:?}"))?;
            HANGING.set(Some(instance));
            Ok("hanging".to_owned())
        }
        ["let-go"] => {
            HANGING.take();
            BELOW.take();
            FETCHING.take();
            Ok("let go".to_owned())
        }
        ["fetch", url] => {
            let response = net::fetch(Request {
                method: "GET".to_owned(),
                url: url.to_string(),
                headers: header(),
                body: Vec::new(),
                limit: 1024,
                cookies: false,
            })
            .await
            .map_err(|error| format!("{error:?}"))?
            .map_err(|failure| format!("{failure:?}"))?;
            Ok(format!(
                "fetched {} {}",
                response.status,
                String::from_utf8_lossy(&response.body)
            ))
        }
        ["fetch-bad", url] => {
            let response = net::fetch(Request {
                method: "GET".to_owned(),
                url: url.to_string(),
                headers: vec![Header {
                    name: HEADER.0.to_owned(),
                    value: "broken\nline".to_owned(),
                }],
                body: Vec::new(),
                limit: 1024,
                cookies: false,
            })
            .await
            .map_err(|error| format!("{error:?}"))?
            .map_err(|failure| format!("{failure:?}"))?;
            Ok(format!("fetched {}", response.status))
        }
        ["hold", url] => {
            let socket = net::Socket::new(url.to_string(), header());
            socket
                .opened()
                .await
                .map_err(|error| format!("{error:?}"))??;
            HELD.set(Some(Rc::new(socket)));
            Ok("holding".to_owned())
        }
        ["hear"] => {
            let socket = HELD.with_borrow(Clone::clone).ok_or("holds no socket")?;
            next_of(&socket).await
        }
        ["panic"] => panic!("asked to panic"),
        ["play", frames] => {
            let frames: usize = frames.parse().map_err(|_| "not a number")?;
            let called = |error: be_wasm_ops::OpError| format!("{error:?}");
            let output = audio::Output::new(Format {
                rate: 8000,
                channels: 1,
            });
            output.opened().await.map_err(called)??;
            let samples = (0..frames).map(|at| at as f32 / frames as f32).collect();
            output.write(samples).await.map_err(called)??;
            output.drained().await.map_err(called)?;
            let played = output.played().await.map_err(called)?;
            Ok(format!("played {played}"))
        }
        ["sleep", milliseconds] => {
            let milliseconds: u64 = milliseconds.parse().map_err(|_| "not a number")?;
            let until = monotonic() + milliseconds * 1_000_000;
            timers::sleep_until(until)
                .await
                .map_err(|error| format!("{error:?}"))?;
            match monotonic() >= until {
                true => Ok("slept".to_owned()),
                false => Err("woke early".to_owned()),
            }
        }
        ["serve", name] => shelf::serve(name).await,
        ["cover", name, title] => {
            let asked = under(name, || shelf::guest::cover(title.to_string()));
            let cover = asked.await.map_err(|error| format!("{error:?}"))?;
            cover
                .map(|cover| format!("covers {}", cover.title))
                .map_err(|missing| format!("{missing:?}"))
        }
        ["restock", name] => {
            let asked = under(name, || shelf::guest::restocked(0));
            let count = asked.await.map_err(|error| format!("{error:?}"))?;
            Ok(format!("restocked to {count}"))
        }
        ["shelve", name] => {
            let asked = under(name, || shelf::guest::shelve(0, 0, 1));
            let fit = asked.await.map_err(|error| format!("{error:?}"))?;
            Ok(format!("shelved {fit}"))
        }
        ["shelve-last", name] => {
            under(name, || shelf::guest::shelve(0, 0, 1)).detach();
            Ok("asked".to_owned())
        }
        ["pages", name] => {
            let mut pages = under(name, || shelf::guest::pages(String::new()));
            let mut heard = 0;
            while pages.recv().await.is_some() {
                heard += 1;
            }
            match pages.failed() {
                Some(error) => Err(format!("{error:?}")),
                None => Ok(format!("heard {heard} pages")),
            }
        }
        ["read-book", name, at] => {
            let at = at.parse().map_err(|_| "not a number")?;
            let kept = BOOKS.with_borrow(|books| books.get(*name).cloned());
            let book = kept.unwrap_or_else(|| {
                let book = under(name, || shelf::guest::Book::new(String::new()));
                let book = Rc::new(book);
                BOOKS.with_borrow_mut(|books| books.insert(name.to_string(), Rc::clone(&book)));
                book
            });
            let page = book.read(at).await.map_err(|error| format!("{error:?}"))?;
            Ok(page.unwrap_or_else(|| "no page".to_owned()))
        }
        ["nap", name] => {
            let slept = under(name, || timers::sleep_until(0)).await;
            slept.map_err(|error| format!("{error:?}"))?;
            Ok("slept".to_owned())
        }
        ["toil"] => {
            be_wasm_ops::guest::spawn(async {
                loop {
                    be_wasm_ops::guest::next_step().await;
                }
            });
            Ok("toiling".to_owned())
        }
        ["let-go-of", name] => {
            shelf::stop(name);
            BOOKS.with_borrow_mut(|books| books.remove(*name));
            SHELVES.with_borrow_mut(|shelves| shelves.remove(*name));
            Ok("let go".to_owned())
        }
        ["now"] => Ok(format!("now {}", monotonic())),
        ["file", name, text] => {
            let path = format!("/data/{name}");
            std::fs::write(&path, text).map_err(|error| error.to_string())?;
            let read = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
            Ok(format!("wrote {read}"))
        }
        ["open", name] => {
            let file = std::fs::File::open(format!("/data/{name}"));
            OPEN.set(Some(file.map_err(|error| error.to_string())?));
            Ok("open".to_owned())
        }
        ["grow", bytes] => {
            let bytes: usize = bytes.parse().map_err(|_| "not a number")?;
            timers::sleep_until(monotonic() + 1)
                .await
                .map_err(|error| format!("{error:?}"))?;
            let mut room = Vec::<u8>::new();
            if std::hint::black_box(&mut room)
                .try_reserve_exact(bytes)
                .is_err()
            {
                return Ok("found no room".to_owned());
            }
            std::mem::forget(room);
            Ok("grew".to_owned())
        }
        ["read", name] => {
            let read = std::fs::read_to_string(format!("/data/{name}"))
                .map_err(|error| error.to_string())?;
            Ok(format!("read {read}"))
        }
        ["large", name, bytes] => {
            let length: usize = bytes.parse().map_err(|_| "not a number")?;
            // A pattern no window's length divides, so a piece moved to the wrong place shows.
            let written: Vec<u8> = (0..length).map(|at| (at % 251) as u8).collect();
            let path = format!("/data/{name}");
            std::fs::write(&path, &written).map_err(|error| error.to_string())?;
            let mut file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
            let mut read = vec![0; length];
            std::io::Read::read_exact(&mut file, &mut read).map_err(|error| error.to_string())?;
            match read == written {
                true => Ok(format!("wrote {length} bytes")),
                false => Err("what was read back differs".to_owned()),
            }
        }
        _ => Err(format!("no command {command:?}")),
    }
}

/// The monotonic clock in nanoseconds, as WASI reads it, which `sleep-until` counts on.
#[cfg(target_os = "wasi")]
fn monotonic() -> u64 {
    // unsafe(ffi)
    #[link(wasm_import_module = "wasi_snapshot_preview1")]
    unsafe extern "C" {
        fn clock_time_get(clock: u32, precision: u64, time: *mut u64) -> u16;
    }
    const MONOTONIC: u32 = 1;
    let mut time = 0;
    // Writes the time into `time`, which outlives the call.
    // unsafe(ffi)
    unsafe { clock_time_get(MONOTONIC, 1, &mut time) };
    time
}

#[cfg(not(target_os = "wasi"))]
fn monotonic() -> u64 {
    0
}

#[cfg(feature = "module")]
be_wasm_guest_abi::guest!(Capable);
